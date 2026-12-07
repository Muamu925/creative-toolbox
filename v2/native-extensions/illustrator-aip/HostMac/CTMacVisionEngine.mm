#import "CTMacVisionEngine.h"

#import <CoreFoundation/CoreFoundation.h>
#import <CoreGraphics/CoreGraphics.h>
#import <CoreText/CoreText.h>
#import <Foundation/Foundation.h>
#import <Vision/Vision.h>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <set>
#include <string>
#include <unordered_map>
#include <vector>

namespace ct_aip {
namespace {

constexpr double kMinExtent = 1e-4;

CGImageRef render_shapes_to_ocr_cgimage(const std::vector<OutlinedShape>& shapes) {
    const BoundingBox box = VectorGlyphRasterizer::compute_bounds(shapes);
    if (!box.valid || box.width() < kMinExtent || box.height() < kMinExtent) {
        return nullptr;
    }

    // Target height >= 160 px for crisp CJK/Latin strokes, capped so huge selections stay fast.
    const double target_min_height = 180.0;
    const double max_canvas = 1400.0;
    const double pad = 28.0;

    double scale = target_min_height / std::max(box.height(), 1.0);
    if (box.width() * scale > max_canvas - 2.0 * pad) {
        scale = (max_canvas - 2.0 * pad) / box.width();
    }
    if (box.height() * scale > max_canvas - 2.0 * pad) {
        scale = (max_canvas - 2.0 * pad) / box.height();
    }
    scale = std::clamp(scale, 0.5, 24.0);

    const int width = std::max(64, static_cast<int>(std::ceil(box.width() * scale + 2.0 * pad)));
    const int height = std::max(64, static_cast<int>(std::ceil(box.height() * scale + 2.0 * pad)));

    CGColorSpaceRef cs = CGColorSpaceCreateDeviceGray();
    if (cs == nullptr) {
        return nullptr;
    }

    CGContextRef ctx = CGBitmapContextCreate(
        nullptr,
        static_cast<size_t>(width),
        static_cast<size_t>(height),
        8,
        static_cast<size_t>(width),
        cs,
        kCGImageAlphaNone
    );
    CGColorSpaceRelease(cs);
    if (ctx == nullptr) {
        return nullptr;
    }

    // Pure white canvas, crisp black filled text (ideal contrast for Vision OCR).
    CGContextSetAllowsAntialiasing(ctx, true);
    CGContextSetShouldAntialias(ctx, true);
    CGContextSetGrayFillColor(ctx, 1.0, 1.0);
    CGContextFillRect(ctx, CGRectMake(0, 0, width, height));

    CGContextSetGrayFillColor(ctx, 0.0, 1.0);

    // Note: OutlinedShape coordinates are y-down (top = box.min_y, bottom = box.max_y).
    // CGBitmapContext is y-up (0 at bottom, height at top), so flip Y.
    auto map_x = [&](double x) -> CGFloat {
        return static_cast<CGFloat>((x - box.min_x) * scale + pad);
    };
    auto map_y = [&](double y) -> CGFloat {
        return static_cast<CGFloat>(static_cast<double>(height) - ((y - box.min_y) * scale + pad));
    };

    for (const auto& shape : shapes) {
        CGMutablePathRef path = CGPathCreateMutable();
        for (const auto& sp : shape.subpaths) {
            if (sp.segments.empty()) {
                continue;
            }
            const auto& first = sp.segments.front();
            CGPathMoveToPoint(path, nullptr, map_x(first.p0.x), map_y(first.p0.y));
            for (const auto& seg : sp.segments) {
                CGPathAddCurveToPoint(
                    path,
                    nullptr,
                    map_x(seg.c1.x),
                    map_y(seg.c1.y),
                    map_x(seg.c2.x),
                    map_y(seg.c2.y),
                    map_x(seg.p3.x),
                    map_y(seg.p3.y)
                );
            }
            if (sp.closed) {
                CGPathCloseSubpath(path);
            }
        }
        CGContextAddPath(ctx, path);
        CGContextEOFillPath(ctx);
        CGPathRelease(path);
    }

    CGImageRef image = CGBitmapContextCreateImage(ctx);
    CGContextRelease(ctx);
    return image;
}

std::vector<uint32_t> decode_utf8_codepoints(const std::string& utf8) {
    std::vector<uint32_t> cps;
    const std::size_t n = utf8.size();
    std::size_t i = 0;
    while (i < n) {
        const unsigned char c = static_cast<unsigned char>(utf8[i]);
        uint32_t cp = 0;
        std::size_t len = 1;
        if ((c & 0x80) == 0) {
            cp = c;
            len = 1;
        } else if ((c & 0xE0) == 0xC0 && i + 1 < n) {
            cp = (c & 0x1F) << 6 | (static_cast<unsigned char>(utf8[i + 1]) & 0x3F);
            len = 2;
        } else if ((c & 0xF0) == 0xE0 && i + 2 < n) {
            cp = ((c & 0x0F) << 12) |
                 ((static_cast<unsigned char>(utf8[i + 1]) & 0x3F) << 6) |
                 (static_cast<unsigned char>(utf8[i + 2]) & 0x3F);
            len = 3;
        } else if ((c & 0xF8) == 0xF0 && i + 3 < n) {
            cp = ((c & 0x07) << 18) |
                 ((static_cast<unsigned char>(utf8[i + 1]) & 0x3F) << 12) |
                 ((static_cast<unsigned char>(utf8[i + 2]) & 0x3F) << 6) |
                 (static_cast<unsigned char>(utf8[i + 3]) & 0x3F);
            len = 4;
        } else {
            ++i;
            continue;
        }
        i += len;
        if (cp > 0x20 && cp != 0x3000) {
            cps.push_back(cp);
        }
    }
    return cps;
}

bool codepoint_to_utf16(uint32_t cp, UniChar out[2], CFIndex& out_len) {
    if (cp <= 0xFFFF) {
        out[0] = static_cast<UniChar>(cp);
        out_len = 1;
        return true;
    }
    if (cp <= 0x10FFFF) {
        const uint32_t v = cp - 0x10000;
        out[0] = static_cast<UniChar>(0xD800 + (v >> 10));
        out[1] = static_cast<UniChar>(0xDC00 + (v & 0x3FF));
        out_len = 2;
        return true;
    }
    return false;
}

struct RenderedCandidateGlyph {
    GlyphBitmap bitmap;
    double glyph_height_at_ref_pt = 0.0;
};

CTFontRef create_ctfont_for_record(const BridgedFontEntry& rec, CGFloat size_pt) {
    if (!rec.postscript_name.empty() && !rec.requires_temp_activation()) {
        CFStringRef ps = CFStringCreateWithCString(
            kCFAllocatorDefault,
            rec.postscript_name.c_str(),
            kCFStringEncodingUTF8
        );
        if (ps != nullptr) {
            CTFontRef font = CTFontCreateWithName(ps, size_pt, nullptr);
            CFRelease(ps);
            if (font != nullptr) {
                CFStringRef actual_ps = CTFontCopyPostScriptName(font);
                bool matches = false;
                if (actual_ps != nullptr) {
                    char buf[256] = {0};
                    if (CFStringGetCString(actual_ps, buf, sizeof(buf), kCFStringEncodingUTF8)) {
                        matches = (rec.postscript_name == buf);
                    }
                    CFRelease(actual_ps);
                }
                if (matches) {
                    return font;
                }
                CFRelease(font);
            }
        }
    }

    if (!rec.path.empty()) {
        CFURLRef url = CFURLCreateFromFileSystemRepresentation(
            kCFAllocatorDefault,
            reinterpret_cast<const UInt8*>(rec.path.c_str()),
            static_cast<CFIndex>(rec.path.size()),
            false
        );
        if (url != nullptr) {
            CFArrayRef descs = CTFontManagerCreateFontDescriptorsFromURL(url);
            CFRelease(url);
            if (descs != nullptr) {
                CTFontRef result = nullptr;
                const CFIndex count = CFArrayGetCount(descs);
                for (CFIndex i = 0; i < count; ++i) {
                    CTFontDescriptorRef desc =
                        static_cast<CTFontDescriptorRef>(CFArrayGetValueAtIndex(descs, i));
                    if (desc == nullptr) {
                        continue;
                    }
                    if (!rec.postscript_name.empty()) {
                        CFStringRef name = static_cast<CFStringRef>(
                            CTFontDescriptorCopyAttribute(desc, kCTFontNameAttribute)
                        );
                        bool match = false;
                        if (name != nullptr) {
                            char buf[256] = {0};
                            if (CFStringGetCString(name, buf, sizeof(buf), kCFStringEncodingUTF8)) {
                                match = (rec.postscript_name == buf);
                            }
                            CFRelease(name);
                        }
                        if (!match && count > 1) {
                            continue;
                        }
                    }
                    result = CTFontCreateWithFontDescriptor(desc, size_pt, nullptr);
                    if (result != nullptr) {
                        break;
                    }
                }
                if (result == nullptr && count > 0) {
                    CTFontDescriptorRef desc =
                        static_cast<CTFontDescriptorRef>(CFArrayGetValueAtIndex(descs, 0));
                    result = CTFontCreateWithFontDescriptor(desc, size_pt, nullptr);
                }
                CFRelease(descs);
                return result;
            }
        }
    }

    return nullptr;
}

RenderedCandidateGlyph rasterize_ctfont_codepoint(
    CTFontRef font,
    uint32_t codepoint,
    int target_size = 64,
    int padding = 4
) {
    RenderedCandidateGlyph out;
    if (font == nullptr || target_size <= 2 * padding) {
        return out;
    }

    UniChar chars[2] = {0, 0};
    CFIndex char_len = 0;
    if (!codepoint_to_utf16(codepoint, chars, char_len)) {
        return out;
    }

    CGGlyph glyphs[2] = {0, 0};
    if (!CTFontGetGlyphsForCharacters(font, chars, glyphs, char_len) || glyphs[0] == 0) {
        return out;
    }

    CGRect bbox = CGRectZero;
    CTFontGetBoundingRectsForGlyphs(font, kCTFontOrientationHorizontal, &glyphs[0], &bbox, 1);
    if (bbox.size.width < 1e-3 || bbox.size.height < 1e-3) {
        return out;
    }
    out.glyph_height_at_ref_pt = static_cast<double>(bbox.size.height);

    const double inner = static_cast<double>(target_size - 2 * padding);
    const double scale = std::min(
        inner / static_cast<double>(bbox.size.width),
        inner / static_cast<double>(bbox.size.height)
    );
    const double drawn_w = static_cast<double>(bbox.size.width) * scale;
    const double drawn_h = static_cast<double>(bbox.size.height) * scale;
    const double off_x = (static_cast<double>(target_size) - drawn_w) * 0.5;
    const double off_y = (static_cast<double>(target_size) - drawn_h) * 0.5;

    std::vector<uint8_t> pixels(static_cast<std::size_t>(target_size) * static_cast<std::size_t>(target_size), 0);
    CGColorSpaceRef cs = CGColorSpaceCreateDeviceGray();
    if (cs == nullptr) {
        return out;
    }

    CGContextRef ctx = CGBitmapContextCreate(
        pixels.data(),
        static_cast<size_t>(target_size),
        static_cast<size_t>(target_size),
        8,
        static_cast<size_t>(target_size),
        cs,
        kCGImageAlphaNone
    );
    CGColorSpaceRelease(cs);
    if (ctx == nullptr) {
        return out;
    }

    // Black background (0), white foreground (255) — matches GlyphBitmap convention.
    CGContextSetAllowsAntialiasing(ctx, true);
    CGContextSetShouldAntialias(ctx, true);
    CGContextSetGrayFillColor(ctx, 1.0, 1.0);

    CGAffineTransform xform = CGAffineTransformIdentity;
    xform = CGAffineTransformTranslate(
        xform,
        static_cast<CGFloat>(off_x - static_cast<double>(bbox.origin.x) * scale),
        static_cast<CGFloat>(off_y - static_cast<double>(bbox.origin.y) * scale)
    );
    xform = CGAffineTransformScale(xform, static_cast<CGFloat>(scale), static_cast<CGFloat>(scale));

    CGPathRef glyph_path = CTFontCreatePathForGlyph(font, glyphs[0], &xform);
    if (glyph_path != nullptr) {
        CGContextAddPath(ctx, glyph_path);
        CGContextFillPath(ctx);
        CGPathRelease(glyph_path);
    } else {
        CGContextSaveGState(ctx);
        CGContextConcatCTM(ctx, xform);
        CGPoint pos = CGPointZero;
        CTFontDrawGlyphs(font, &glyphs[0], &pos, 1, ctx);
        CGContextRestoreGState(ctx);
    }
    CGContextRelease(ctx);

    // Flip vertically so row 0 corresponds to top (matching VectorGlyphRasterizer y-down layout).
    GlyphBitmap bmp;
    bmp.width = target_size;
    bmp.height = target_size;
    bmp.pixels.resize(pixels.size());
    for (int y = 0; y < target_size; ++y) {
        const int src_y = target_size - 1 - y;
        std::copy_n(
            pixels.data() + static_cast<std::size_t>(src_y) * static_cast<std::size_t>(target_size),
            static_cast<std::size_t>(target_size),
            bmp.pixels.data() + static_cast<std::size_t>(y) * static_cast<std::size_t>(target_size)
        );
    }

    out.bitmap = std::move(bmp);
    return out;
}

std::vector<BridgedFontEntry> collect_system_fallback_fonts(bool prefer_cjk, std::size_t max_fonts) {
    std::vector<BridgedFontEntry> records;
    CTFontCollectionRef collection = CTFontCollectionCreateFromAvailableFonts(nullptr);
    if (collection == nullptr) {
        return records;
    }
    CFArrayRef descs = CTFontCollectionCreateMatchingFontDescriptors(collection);
    CFRelease(collection);
    if (descs == nullptr) {
        return records;
    }

    std::set<std::string> seen_ps;
    const CFIndex count = CFArrayGetCount(descs);
    for (CFIndex i = 0; i < count && records.size() < max_fonts; ++i) {
        CTFontDescriptorRef desc =
            static_cast<CTFontDescriptorRef>(CFArrayGetValueAtIndex(descs, i));
        if (desc == nullptr) {
            continue;
        }
        CFStringRef ps_ref =
            static_cast<CFStringRef>(CTFontDescriptorCopyAttribute(desc, kCTFontNameAttribute));
        if (ps_ref == nullptr) {
            continue;
        }
        char ps_buf[256] = {0};
        const bool got_ps = CFStringGetCString(ps_ref, ps_buf, sizeof(ps_buf), kCFStringEncodingUTF8);
        CFRelease(ps_ref);
        if (!got_ps || ps_buf[0] == '\0' || ps_buf[0] == '.') {
            continue;
        }
        std::string ps_name(ps_buf);
        if (!seen_ps.insert(ps_name).second) {
            continue;
        }

        // Fast filter: when looking for CJK text, prioritize PingFang/Hiragino/Songti/Heiti/ST*/Noto/SourceHan
        if (prefer_cjk) {
            const bool likely_cjk =
                ps_name.find("PingFang") != std::string::npos ||
                ps_name.find("Hiragino") != std::string::npos ||
                ps_name.find("Song") != std::string::npos ||
                ps_name.find("Hei") != std::string::npos ||
                ps_name.find("Kai") != std::string::npos ||
                ps_name.find("ST") == 0 ||
                ps_name.find("Noto") != std::string::npos ||
                ps_name.find("SourceHan") != std::string::npos ||
                ps_name.find("Alibaba") != std::string::npos ||
                ps_name.find("MiSans") != std::string::npos ||
                ps_name.find("Fang") != std::string::npos ||
                ps_name.find("Yuanti") != std::string::npos ||
                ps_name.find("Lanting") != std::string::npos;
            if (!likely_cjk) {
                continue;
            }
        }

        BridgedFontEntry rec;
        rec.font_id = "sys-" + ps_name;
        rec.postscript_name = ps_name;
        rec.source = "system";
        rec.activated = true;

        CFStringRef fam_ref = static_cast<CFStringRef>(
            CTFontDescriptorCopyAttribute(desc, kCTFontFamilyNameAttribute)
        );
        if (fam_ref != nullptr) {
            char fam_buf[256] = {0};
            if (CFStringGetCString(fam_ref, fam_buf, sizeof(fam_buf), kCFStringEncodingUTF8)) {
                rec.family = fam_buf;
            }
            CFRelease(fam_ref);
        }
        if (rec.family.empty()) {
            rec.family = ps_name;
        }

        CFStringRef style_ref = static_cast<CFStringRef>(
            CTFontDescriptorCopyAttribute(desc, kCTFontStyleNameAttribute)
        );
        if (style_ref != nullptr) {
            char style_buf[128] = {0};
            if (CFStringGetCString(style_ref, style_buf, sizeof(style_buf), kCFStringEncodingUTF8)) {
                rec.style = style_buf;
            }
            CFRelease(style_ref);
        }
        if (rec.style.empty()) {
            rec.style = "Regular";
        }
        records.push_back(std::move(rec));
    }

    CFRelease(descs);
    return records;
}

double bitmap_ink_complexity(const GlyphBitmap& bmp) {
    if (!bmp.valid()) {
        return 0.0;
    }
    int fg = 0;
    int edges = 0;
    for (int y = 1; y < bmp.height - 1; ++y) {
        for (int x = 1; x < bmp.width - 1; ++x) {
            const uint8_t v = bmp.pixels[static_cast<std::size_t>(y) * static_cast<std::size_t>(bmp.width) + static_cast<std::size_t>(x)];
            if (v >= 128) {
                ++fg;
            }
            const uint8_t vr = bmp.pixels[static_cast<std::size_t>(y) * static_cast<std::size_t>(bmp.width) + static_cast<std::size_t>(x + 1)];
            const uint8_t vd = bmp.pixels[static_cast<std::size_t>(y + 1) * static_cast<std::size_t>(bmp.width) + static_cast<std::size_t>(x)];
            if ((v >= 128) != (vr >= 128) || (v >= 128) != (vd >= 128)) {
                ++edges;
            }
        }
    }
    return static_cast<double>(edges) + 0.1 * static_cast<double>(fg);
}

} // namespace

VisionOcrResult MacVisionFontEngine::recognize_outlines(const std::vector<OutlinedShape>& shapes) {
    VisionOcrResult result;
    if (shapes.empty()) {
        result.error = "empty_shapes";
        return result;
    }

    @autoreleasepool {
        CGImageRef cg_img = render_shapes_to_ocr_cgimage(shapes);
        if (cg_img == nullptr) {
            result.error = "rasterize_failed";
            return result;
        }

        VNRecognizeTextRequest* request = [[VNRecognizeTextRequest alloc] init];
        request.recognitionLevel = VNRequestTextRecognitionLevelAccurate;
        request.usesLanguageCorrection = YES;
        request.recognitionLanguages = @[ @"zh-Hans", @"zh-Hant", @"en-US" ];

        VNImageRequestHandler* handler =
            [[VNImageRequestHandler alloc] initWithCGImage:cg_img options:@{}];
        NSError* ns_err = nil;
        const BOOL performed = [handler performRequests:@[ request ] error:&ns_err];
        CGImageRelease(cg_img);

        if (!performed || ns_err != nil) {
            result.error = ns_err != nil ? std::string([[ns_err localizedDescription] UTF8String])
                                         : "vision_request_failed";
            return result;
        }

        NSArray<VNRecognizedTextObservation*>* observations = request.results;
        if (observations == nil || observations.count == 0) {
            result.error = "no_text_detected";
            return result;
        }

        struct ObsLine {
            double y_top;
            double x_left;
            std::string text;
            double confidence;
        };
        std::vector<ObsLine> lines;
        lines.reserve(observations.count);

        for (VNRecognizedTextObservation* obs in observations) {
            NSArray<VNRecognizedText*>* top = [obs topCandidates:1];
            if (top == nil || top.count == 0) {
                continue;
            }
            VNRecognizedText* best = top[0];
            if (best.string == nil || best.string.length == 0) {
                continue;
            }
            const CGRect bb = obs.boundingBox;
            ObsLine line;
            line.y_top = static_cast<double>(bb.origin.y + bb.size.height);
            line.x_left = static_cast<double>(bb.origin.x);
            line.text = std::string([best.string UTF8String]);
            line.confidence = static_cast<double>(best.confidence);
            lines.push_back(std::move(line));
        }

        if (lines.empty()) {
            result.error = "empty_candidates";
            return result;
        }

        // Vision coordinates: origin at bottom-left, so higher y_top means higher on screen.
        std::sort(lines.begin(), lines.end(), [](const ObsLine& a, const ObsLine& b) {
            if (std::fabs(a.y_top - b.y_top) > 0.06) {
                return a.y_top > b.y_top;
            }
            return a.x_left < b.x_left;
        });

        double conf_sum = 0.0;
        std::string combined;
        for (std::size_t i = 0; i < lines.size(); ++i) {
            if (i > 0) {
                combined.push_back('\n');
            }
            combined += lines[i].text;
            result.lines.push_back(lines[i].text);
            conf_sum += lines[i].confidence;
        }

        result.ok = !combined.empty();
        result.text = std::move(combined);
        result.confidence = conf_sum / static_cast<double>(lines.size());
    }

    return result;
}

FontMatchSummary MacVisionFontEngine::match_fonts(
    const std::vector<GlyphCell>& cells,
    const std::string& recognized_utf8,
    const BridgedFontIndex& bridged_index,
    std::size_t top_k
) {
    FontMatchSummary summary;
    if (cells.empty()) {
        return summary;
    }

    // 1. Estimate raw median cell height (in Illustrator points)
    std::vector<double> heights;
    heights.reserve(cells.size());
    for (const auto& c : cells) {
        if (c.bounds.valid && c.bounds.height() > 0.5) {
            heights.push_back(c.bounds.height());
        }
    }
    double median_cell_height = 12.0;
    if (!heights.empty()) {
        std::sort(heights.begin(), heights.end());
        median_cell_height = heights[heights.size() / 2];
        summary.estimated_font_size_pt = std::clamp(median_cell_height * 1.12, 4.0, 720.0);
    }

    const std::vector<uint32_t> codepoints = decode_utf8_codepoints(recognized_utf8);
    if (codepoints.empty()) {
        return summary;
    }

    // 2. Pick up to 3 representative (cell, codepoint) probe pairs for robust font scoring
    struct ProbePair {
        GlyphBitmap outlined_bmp;
        double cell_height_pt = 12.0;
        uint32_t codepoint = 0;
        double complexity = 0.0;
    };
    std::vector<ProbePair> probes;

    if (cells.size() == codepoints.size()) {
        std::vector<ProbePair> all_pairs;
        all_pairs.reserve(cells.size());
        for (std::size_t i = 0; i < cells.size(); ++i) {
            GlyphBitmap bmp = VectorGlyphRasterizer::rasterize(cells[i].shapes, 64, 4);
            if (!bmp.valid()) {
                continue;
            }
            ProbePair p;
            p.complexity = bitmap_ink_complexity(bmp);
            p.outlined_bmp = std::move(bmp);
            p.cell_height_pt = cells[i].bounds.height();
            p.codepoint = codepoints[i];
            all_pairs.push_back(std::move(p));
        }
        std::sort(all_pairs.begin(), all_pairs.end(), [](const ProbePair& a, const ProbePair& b) {
            return a.complexity > b.complexity;
        });
        const std::size_t take = std::min<std::size_t>(3, all_pairs.size());
        for (std::size_t i = 0; i < take; ++i) {
            probes.push_back(std::move(all_pairs[i]));
        }
    } else {
        // Fallback when OCR char count != clustered cell count: pair the highest-complexity cell
        // with the first complex CJK/alphanumeric codepoint.
        std::size_t best_cell_idx = 0;
        double best_comp = -1.0;
        GlyphBitmap best_bmp;
        for (std::size_t i = 0; i < cells.size(); ++i) {
            GlyphBitmap bmp = VectorGlyphRasterizer::rasterize(cells[i].shapes, 64, 4);
            const double comp = bitmap_ink_complexity(bmp);
            if (bmp.valid() && comp > best_comp) {
                best_comp = comp;
                best_cell_idx = i;
                best_bmp = std::move(bmp);
            }
        }
        if (best_bmp.valid()) {
            uint32_t target_cp = codepoints.front();
            for (uint32_t cp : codepoints) {
                if (cp >= 0x4E00 && cp <= 0x9FFF) {
                    target_cp = cp;
                    break;
                }
            }
            ProbePair p;
            p.outlined_bmp = std::move(best_bmp);
            p.cell_height_pt = cells[best_cell_idx].bounds.height();
            p.codepoint = target_cp;
            p.complexity = best_comp;
            probes.push_back(std::move(p));
        }
    }

    if (probes.empty()) {
        return summary;
    }

    bool has_cjk = false;
    for (uint32_t cp : codepoints) {
        if (cp >= 0x2E80) {
            has_cjk = true;
            break;
        }
    }

    // 3. Build candidate font pool: synced Font Shelf index (capped at 160) + system fallback
    std::vector<BridgedFontEntry> pool;
    std::set<std::string> seen_ids;
    if (bridged_index.valid && !bridged_index.fonts.empty()) {
        for (const auto& f : bridged_index.fonts) {
            if (pool.size() >= 160) {
                break;
            }
            const std::string key = !f.postscript_name.empty() ? f.postscript_name : f.font_id;
            if (seen_ids.insert(key).second) {
                pool.push_back(f);
            }
        }
    }
    if (pool.size() < 40) {
        auto fallback = collect_system_fallback_fonts(has_cjk, 120);
        for (auto& f : fallback) {
            if (seen_ids.insert(f.postscript_name).second) {
                pool.push_back(std::move(f));
            }
        }
        if (pool.empty() && has_cjk) {
            pool = collect_system_fallback_fonts(false, 120);
        }
    }

    // 4. Score each candidate font across probe pairs using CoreText + GlyphMatchScorer v2
    constexpr CGFloat kRefPt = 56.0;
    struct AggScore {
        const BridgedFontEntry* record = nullptr;
        double score_sum = 0.0;
        double iou_sum = 0.0;
        double proj_sum = 0.0;
        double edge_sum = 0.0;
        double calibrated_pt_sum = 0.0;
        int matched_probes = 0;
    };
    std::vector<AggScore> scores;

    @autoreleasepool {
        for (const auto& rec : pool) {
            CTFontRef ct_font = create_ctfont_for_record(rec, kRefPt);
            if (ct_font == nullptr) {
                continue;
            }

            AggScore agg;
            agg.record = &rec;

            for (const auto& probe : probes) {
                RenderedCandidateGlyph rendered = rasterize_ctfont_codepoint(ct_font, probe.codepoint, 64, 4);
                if (!rendered.bitmap.valid() || rendered.glyph_height_at_ref_pt < 1e-2) {
                    continue;
                }
                CandidateGlyph cg;
                cg.font_id = rec.font_id;
                cg.family = rec.family;
                cg.style = rec.style;
                cg.requires_temp_activation = rec.requires_temp_activation();
                cg.bitmap = std::move(rendered.bitmap);

                const auto ranked = GlyphMatchScorer::rank_candidates(probe.outlined_bmp, {cg}, 1);
                if (!ranked.empty()) {
                    agg.score_sum += ranked[0].score;
                    agg.iou_sum += ranked[0].iou;
                    agg.proj_sum += ranked[0].projection_similarity;
                    agg.edge_sum += ranked[0].edge_similarity;
                    const double ratio = rendered.glyph_height_at_ref_pt / static_cast<double>(kRefPt);
                    if (ratio > 0.15 && probe.cell_height_pt > 0.5) {
                        agg.calibrated_pt_sum += probe.cell_height_pt / ratio;
                    }
                    ++agg.matched_probes;
                }
            }

            CFRelease(ct_font);
            ++summary.evaluated_fonts;

            if (agg.matched_probes > 0) {
                scores.push_back(agg);
            }
        }
    }

    std::sort(scores.begin(), scores.end(), [](const AggScore& a, const AggScore& b) {
        const double sa = a.score_sum / static_cast<double>(a.matched_probes);
        const double sb = b.score_sum / static_cast<double>(b.matched_probes);
        if (std::fabs(sa - sb) > 1e-6) {
            return sa > sb;
        }
        return a.record->family < b.record->family;
    });

    const std::size_t out_n = std::min(top_k, scores.size());
    for (std::size_t i = 0; i < out_n; ++i) {
        const auto& s = scores[i];
        const double denom = static_cast<double>(s.matched_probes);
        const double avg_score = s.score_sum / denom;

        MatchedFontCandidate cand;
        cand.font_id = s.record->font_id;
        cand.family = s.record->family;
        cand.style = s.record->style;
        cand.postscript_name = s.record->postscript_name;
        cand.file_path = s.record->path;
        cand.requires_temp_activation = s.record->requires_temp_activation();
        cand.score = avg_score;
        cand.iou = s.iou_sum / denom;
        cand.projection_similarity = s.proj_sum / denom;
        cand.edge_similarity = s.edge_sum / denom;
        if (avg_score >= 0.78) {
            cand.confidence = ConfidenceLevel::High;
        } else if (avg_score >= 0.58) {
            cand.confidence = ConfidenceLevel::Medium;
        } else {
            cand.confidence = ConfidenceLevel::Low;
        }
        summary.candidates.push_back(std::move(cand));
    }

    if (summary.candidates.size() >= 2 &&
        (summary.candidates[0].score - summary.candidates[1].score) < 0.03) {
        summary.candidates[0].ambiguous_top2 = true;
        summary.candidates[1].ambiguous_top2 = true;
    }

    if (!scores.empty() && scores[0].calibrated_pt_sum > 0.0) {
        const double pt = scores[0].calibrated_pt_sum / static_cast<double>(scores[0].matched_probes);
        // Round to nearest 0.5 pt for clean Illustrator typography
        summary.estimated_font_size_pt = std::clamp(std::round(pt * 2.0) / 2.0, 4.0, 720.0);
    }

    return summary;
}

} // namespace ct_aip
