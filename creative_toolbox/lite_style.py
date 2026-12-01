"""Scaled Tk styles and surfaces for the standalone autosave window."""
from math import hypot, sqrt
from pathlib import Path
import sys
import tkinter as tk
from tkinter import font, ttk


BG = "#ffffff"
SURFACE = "#ffffff"
WASH = "#f8fafd"
INK = "#22252a"
MUTED = "#565f6d"
FOCUS = "#466fa7"
LINE = "#dce2ea"


def rgb(value):
    return tuple(int(value[i:i + 2], 16) for i in (1, 3, 5))


def blend(ground, tint, opacity):
    return tuple(round(base + (over - base) * opacity) for base, over in zip(ground, tint))


def clamp(amount):
    return min(1, max(0, amount))


class LiteStyle:
    def __init__(self, root):
        self.root = root
        self.scale = root.winfo_fpixels("1i") / 96
        self.style = ttk.Style(root)
        self.style.theme_use("clam")
        self.images = []
        self.status_images = {}
        family = "Microsoft YaHei UI" if sys.platform == "win32" else "PingFang SC"
        p = self.px
        self.body = font.Font(root=root, family=family, size=-p(13))
        self.small = font.Font(root=root, family=family, size=-p(12))
        self.semibold = font.Font(root=root, family=family, size=-p(13), weight="bold")
        self.style.configure(".", font=self.body, foreground=INK, background=BG)
        for name, size, weight, background, foreground in (
            ("Title", 26, "bold", BG, INK),
            ("Caption", 12, "normal", BG, MUTED),
            ("Section", 16, "bold", BG, INK),
            ("Mode", 26, "bold", WASH, INK),
            ("ModeNote", 13, "normal", WASH, MUTED),
            ("Live", 13, "bold", WASH, INK),
            ("Error", 12, "normal", BG, "#963a30"),
        ):
            self.style.configure(name + ".TLabel", font=(family, -p(size), weight), background=background,
                                 foreground=foreground)
        self.style.configure("Status.TFrame", background=WASH)
        self.style.configure("Paper.TFrame", background=SURFACE)
        self.style.configure("StatusBody.TFrame", background=WASH)
        self.style.configure("TSeparator", background=LINE)
        self.surface("Status.TFrame", "StatusFrame", WASH, "#e5ebf4", BG, 23)
        self.surface("Paper.TFrame", "PaperFrame", SURFACE, LINE, BG, 16)

        for name, matte in (("Primary", WASH), ("DialogPrimary", BG)):
            self.button(name, "Button", matte,
                        (INK, INK), ("#353a43", "#353a43"), ("#191d23", "#191d23"),
                        ("#eceff4", LINE), ("#353a43", "#8eadd6"), primary=True)
        for name, base, kind in (("TButton", BG, "Button"), ("OnStatus", WASH, "Button"),
                                 ("Utility", BG, "Button"),
                                 ("Utility", BG, "Menubutton")):
            quiet = name == "Utility"
            self.button(name, kind, base, (base, base) if quiet else (SURFACE, LINE),
                        ("#f0f3f7", "#f0f3f7") if quiet else ("#f5f7fb", "#cfd8e5"),
                        ("#e7edf5", "#cfd8e5"), (base, base) if quiet else ("#f0f3f7", LINE),
                        (SURFACE, FOCUS), semibold=not quiet)
        self.configure_fields()

    def px(self, value):
        return round(value * self.scale)

    def swatch(self, radius, fill, stroke, matte):
        """Create a nine-slice image so corners keep their shape as a control grows."""
        radius = max(2, self.px(radius))
        edge = radius + 1
        size = 2 * edge + 1
        width = max(1, self.px(1))
        colors = [rgb(value) for value in (fill, stroke, matte)]
        pic = tk.PhotoImage(master=self.root, width=size, height=size)
        rows = []
        for y in range(size):
            row = []
            for x in range(size):
                dx = max(radius - x - .5, x + .5 - (size - radius), 0)
                dy = max(radius - y - .5, y + .5 - (size - radius), 0)
                distance = radius - hypot(dx, dy)
                # The straight edges also need a one-pixel outline.
                distance = min(distance, x + .5, y + .5, size - x - .5, size - y - .5)
                outer = min(1, max(0, distance + .5))
                inner = min(1, max(0, distance + .5 - width))
                channels = [round(f * inner + s * (outer - inner) + m * (1 - outer))
                            for f, s, m in zip(*colors)]
                row.append("#%02x%02x%02x" % tuple(channels))
            rows.append("{" + " ".join(row) + "}")
        pic.put(" ".join(rows))
        self.images.append(pic)
        return pic, edge

    def surface(self, style, element, fill, stroke, matte, radius):
        image, inset = self.swatch(radius, fill, stroke, matte)
        self.style.element_create(element, "image", image, border=inset, padding=0, sticky="nsew")
        self.style.layout(style, [(element, {"sticky": "nsew"})])

    def button(self, name, kind, matte, normal, active, pressed, disabled, focus, *,
               primary=False, semibold=True):
        p = self.px
        element = f"Lite.{name}.{kind}.rim"
        style = name if name == "TButton" else f"{name}.T{kind}"
        radius = 15 if primary else 11
        image, inset = self.swatch(radius, *normal, matte)
        states = [(state, self.swatch(radius, *pair, matte)[0])
                  for state, pair in (("disabled", disabled), ("pressed", pressed),
                                      ("focus", focus), ("active", active))]
        self.style.element_create(element, "image", image, *states, border=inset, padding=0, sticky="nsew")
        self.style.layout(style, [(element, {"sticky": "nsew", "children": [
            (f"{kind}.padding", {"sticky": "nsew", "children": [(f"{kind}.label", {"sticky": "nswe"})]})
        ]})])
        self.style.configure(style, font=self.semibold if semibold else self.body,
                             foreground=SURFACE if primary else INK, padding=(p(12), p(7)), anchor="center", width=0)
        self.style.map(style, foreground=[("disabled", "#6c7582")])

    def configure_fields(self):
        p, s = self.px, self.style
        for part in ("TEntry", "TCombobox", "TSpinbox"):
            s.configure(part, font=self.body, foreground=INK, fieldbackground=SURFACE, background=SURFACE,
                        bordercolor=LINE, lightcolor=SURFACE, darkcolor=SURFACE,
                        insertcolor=INK, padding=p(6), arrowsize=p(12))
            s.map(part, bordercolor=[("focus", FOCUS)], fieldbackground=[("disabled", "#eff2f6")])
        s.configure("TCheckbutton", background=BG, padding=(0, p(5)))
        s.map("TCheckbutton", background=[("active", BG)], indicatorbackground=[("selected", INK)])
        s.configure("Treeview", background=SURFACE, fieldbackground=SURFACE, borderwidth=0,
                    relief="flat", rowheight=p(34))
        s.layout("Treeview", [("Treeview.treearea", {"sticky": "nsew"})])
        s.configure("Treeview.Heading", font=self.small, foreground=MUTED, background="#f3f6fa",
                    relief="flat", borderwidth=0, padding=(p(10), p(7)))
        s.map("Treeview", background=[("selected focus", "#dbe7f3"), ("selected", "#e8eef5")],
              foreground=[("selected", "#274e77")])
        s.configure("Vertical.TScrollbar", background="#c4cdda", troughcolor=SURFACE,
                    borderwidth=0, relief="flat", arrowsize=p(9))
        thumb, inset = self.swatch(3, "#b9c6d8", "#b9c6d8", SURFACE)
        track = tk.PhotoImage(master=self.root, width=1, height=1)
        track.put(SURFACE, to=(0, 0))
        self.images.append(track)
        s.element_create("Lite.Scrollbar.thumb", "image", thumb, border=inset, padding=0, sticky="nsew")
        s.element_create("Lite.Scrollbar.trough", "image", track, padding=0, sticky="nsew")
        s.layout("Vertical.TScrollbar", [("Lite.Scrollbar.trough", {"sticky": "ns", "children": [
            ("Lite.Scrollbar.thumb", {"sticky": "nsew"})
        ]})])

    def brand_icon(self):
        folder = Path(__file__).with_name("resources")
        size = self.px(40)
        assets = (32, 48, 64)
        closest = min(assets, key=lambda candidate: (abs(candidate - size), -candidate))
        path = folder / f"toolbox-{closest}.png"
        return tk.PhotoImage(master=self.root, file=path) if path.is_file() else None

    def status_image(self, mode):
        if mode in self.status_images:
            return self.status_images[mode]
        light, dark = {
            "observe": ("#5b9be1", "#15549e"),
            "auto": ("#6ab7ac", "#1d625d"),
            "pause": ("#efad60", "#a44e29"),
            "unavailable": ("#afb8c4", "#66717e"),
        }[mode]
        light, dark = rgb(light), rgb(dark)
        paper, white = rgb(WASH), (255, 255, 255)
        width, height = self.px(156), self.px(68)
        rows = []
        for row in range(height):
            y = (row + .5) / self.scale
            pixels = []
            for col in range(width):
                x = (col + .5) / self.scale
                # A lit sphere sits behind the right edge of a frosted pane.
                nx, ny = (x - 100) / 25, (y - 34) / 25
                distance = hypot(nx, ny)
                shadow = clamp(1 - hypot((x - 99) / 47, (y - 59) / 8))
                color = blend(paper, (105, 123, 148), .17 * shadow)
                if distance < 1.04:
                    depth = sqrt(max(0, 1 - distance**2))
                    lit = clamp(.32 + .45 * depth - .3 * nx - .35 * ny)
                    orb = blend(dark, light, lit)
                    shine = clamp(1 - 2.0 * hypot(nx + .37, ny + .46)) ** 2
                    orb = blend(orb, white, .74 * shine)
                    color = blend(color, orb, clamp((1 - distance) * 25 * self.scale + .5))
                pane_x = max(34 - x, x - 89, 0)
                pane_y = max(17 - y, y - 51, 0)
                pane = (11 - hypot(pane_x, pane_y)) * self.scale
                if pane > -.5:
                    frost = blend(paper, white, .46)
                    haze = clamp((1.45 - distance) / 1.11)
                    frost = blend(frost, light, .68 * haze**2)
                    edge = clamp(pane + .5)
                    frost = blend(frost, white, .78 * (1 - clamp(pane - .5)))
                    color = blend(color, frost, edge)
                pixels.append("#%02x%02x%02x" % color)
            rows.append("{" + " ".join(pixels) + "}")
        result = tk.PhotoImage(master=self.root, width=width, height=height)
        result.put(" ".join(rows))
        self.status_images[mode] = result
        return result
