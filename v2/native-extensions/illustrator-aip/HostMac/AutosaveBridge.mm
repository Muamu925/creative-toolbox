#import <Foundation/Foundation.h>
#include "AutosaveBridge.hpp"
#include <cmath>
#include <filesystem>
#include <system_error>

namespace ct_aip {
static NSString* ns(const std::string& s) {
    return [[NSString alloc] initWithBytes:s.data() length:s.size() encoding:NSUTF8StringEncoding];
}

bool disk_write_observed(bool save_ok, bool existed, double before, bool exists, double after) {
    return save_ok && exists && (!existed || after != before);
}

static bool write_data(const std::string& file, NSData* data) {
    std::error_code ec;
    auto parent = std::filesystem::path(file).parent_path();
    if (!parent.empty()) std::filesystem::create_directories(parent, ec);
    return !ec && data && [data writeToFile:ns(file) options:NSDataWritingAtomic error:nil];
}

bool atomic_text_write(const std::string& file, const std::string& text) {
    @autoreleasepool { return write_data(file, [NSData dataWithBytes:text.data() length:text.size()]); }
}

bool read_guard_config(const std::string& file, bool& enabled, int& minutes, bool& only_saved) {
    @autoreleasepool {
        NSData* bytes = [NSData dataWithContentsOfFile:ns(file)];
        id object = bytes ? [NSJSONSerialization JSONObjectWithData:bytes options:0 error:nil] : nil;
        if (![object isKindOfClass:NSDictionary.class]) return false;
        NSNumber *on = object[@"enabled"], *interval = object[@"interval_minutes"], *saved = object[@"only_saved_documents"];
        auto boolean = [](id n) { return [n isKindOfClass:NSNumber.class] && CFGetTypeID((__bridge CFTypeRef)n) == CFBooleanGetTypeID(); };
        if (!boolean(on) || !boolean(saved) || ![interval isKindOfClass:NSNumber.class] || boolean(interval)) return false;
        double n = interval.doubleValue;
        if (n < 1 || n > 120 || std::floor(n) != n) return false;
        enabled = on.boolValue; minutes = static_cast<int>(n); only_saved = saved.boolValue;
        return true;
    }
}

bool update_history_file(const std::string& file, const HistoryEntry& entry) {
    @autoreleasepool {
        NSString* path = ns(entry.path);
        NSString* written = ns(entry.written_path);
        NSString* status = ns(entry.status);
        if (!path || !written || !status) return false;
        NSError* readError = nil;
        NSData* bytes = [NSData dataWithContentsOfFile:ns(file) options:0 error:&readError];
        NSMutableDictionary* history = nil;
        if (bytes) {
            if (bytes.length > 2 * 1024 * 1024) return false;
            id object = [NSJSONSerialization JSONObjectWithData:bytes options:0 error:nil];
            if (![object isKindOfClass:NSDictionary.class] || ![object[@"documents"] isKindOfClass:NSArray.class])
                return false;
            NSNumber* schema = object[@"schema"];
            if (![schema isKindOfClass:NSNumber.class] || CFGetTypeID((__bridge CFTypeRef)schema) == CFBooleanGetTypeID()
                || schema.doubleValue != 1 || [object[@"documents"] count] > 100) return false;
            history = [object mutableCopy];
        } else if ([readError.domain isEqualToString:NSCocoaErrorDomain] && readError.code == NSFileReadNoSuchFileError) {
            history = [@{@"schema": @1, @"documents": @[]} mutableCopy];
        } else { return false; }

        NSMutableArray* others = [NSMutableArray array];
        NSMutableDictionary* updated = nil;
        NSMutableSet* seenPaths = [NSMutableSet set];
        for (id document in history[@"documents"]) {
            if (![document isKindOfClass:NSDictionary.class] || ![document[@"path"] isKindOfClass:NSString.class])
                return false;
            if ([seenPaths containsObject:document[@"path"]] ||
                ![document[@"recordedAt"] isKindOfClass:NSNumber.class] ||
                ![@[@"seen",@"requested",@"updated",@"unconfirmed"] containsObject:document[@"status"] ?: NSNull.null]) return false;
            [seenPaths addObject:document[@"path"]];
            if ([document[@"path"] isEqualToString:path]) {
                updated = [document mutableCopy];
            } else [others addObject:document];
        }
        if (!updated) updated = [NSMutableDictionary dictionary];
        [updated addEntriesFromDictionary:@{@"path":path, @"status":status, @"writtenPath":written,
            @"fileModifiedAt":@(entry.file_modified_at), @"requestedAt":@(entry.requested_at), @"recordedAt":@(entry.recorded_at)}];
        if (others.count == 100) {
            NSUInteger oldest = 0;
            for (NSUInteger i = 1; i < others.count; ++i) {
                if ([others[i][@"recordedAt"] doubleValue] < [others[oldest][@"recordedAt"] doubleValue]) oldest = i;
            }
            [others removeObjectAtIndex:oldest];
        }
        [others insertObject:updated atIndex:0];
        history[@"documents"] = others;
        return write_data(file, [NSJSONSerialization dataWithJSONObject:history options:0 error:nil]);
    }
}

} // namespace ct_aip
