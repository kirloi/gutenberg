"""Lays the letters of a font out as a .sketch file, named and in rows, to test with.
python3 tools/font-to-sketch.py Regular.otf out.sketch [letters]"""
import json, sys, uuid, zipfile
from fontTools.ttLib import TTFont
from fontTools.pens.basePen import BasePen
from fontTools.pens.boundsPen import BoundsPen

ROWS = ["ABCDEFGHIJKLM", "NOPQRSTUVWXYZ", "abcdefghijklm", "nopqrstuvwxyz", "0123456789", ".,:;!?-–'\"()/&€", "´`ˆ˜¨¸"]
class Pen(BasePen):
    def __init__(s, g): super().__init__(g); s.c = []
    def _moveTo(s, p): s.c.append([[p, None, None]])
    def _lineTo(s, p): s.c[-1].append([p, None, None])
    def _curveToOne(s, a, b, p): s.c[-1][-1][2] = a; s.c[-1].append([p, b, None])
    def _closePath(s):
        c = s.c[-1]
        if len(c) > 1 and c[0][0] == c[-1][0]: c[0][1] = c[-1][1]; c.pop()

uid = lambda: str(uuid.uuid4()).upper()
def rect(x, y, w, h): return {"_class": "rect", "constrainProportions": False, "x": x, "y": y, "width": w, "height": h}
def layer(cls, name, frame, **k):
    return {"_class": cls, "do_objectID": uid(), "booleanOperation": -1, "isFlippedHorizontal": False, "isFlippedVertical": False,
            "isLocked": False, "isVisible": True, "name": name, "rotation": 0, "frame": frame, **k}
def main(src, out, only=None):
    font = TTFont(src); gs = font.getGlyphSet(); cmap = font.getBestCmap(); k = 200 / font["head"].unitsPerEm
    layers = []
    for r, row in enumerate(ROWS):
        x, base = 40, 200 + r * 280
        for ch in row:
            if ord(ch) not in cmap or (only and ch not in only): continue
            pen = Pen(gs); gs[cmap[ord(ch)]].draw(pen)
            def box(cs):
                q = [p for c in cs for n in c for p in n if p]
                return min(p[0] for p in q), min(p[1] for p in q), max(p[0] for p in q), max(p[1] for p in q)
            X0, Y0, X1, Y1 = box(pen.c)
            subs = []
            for c in pen.c:
                a, b, d, e = box([c]); w, h = max(d - a, 1e-6), max(e - b, 1e-6)
                s = lambda p: "{%r, %r}" % ((p[0] - a) / w, (e - p[1]) / h)
                pts = [{"_class": "curvePoint", "cornerRadius": 0, "curveMode": 4 if i or o else 1, "point": s(p), "curveTo": s(i or p), "curveFrom": s(o or p),
                        "hasCurveTo": bool(i), "hasCurveFrom": bool(o)} for p, i, o in c]
                subs.append(layer("shapePath", "Path", rect((a - X0) * k, (Y1 - e) * k, w * k, h * k), isClosed=True, edited=True, pointRadiusBehaviour=1, points=pts))
            fill = {"_class": "style", "fills": [{"_class": "fill", "isEnabled": True, "fillType": 0}], "borders": []}
            layers.append(layer("shapeGroup", ch, rect(x, base - Y1 * k, (X1 - X0) * k, (Y1 - Y0) * k), layers=subs, windingRule=1, style=fill))
            x += (X1 - X0) * k + 40
    page = layer("page", "Letters", rect(0, 0, 0, 0), layers=layers)
    doc = {"_class": "document", "do_objectID": uid(), "pages": [{"_class": "MSJSONFileReference", "_ref_class": "MSImmutablePage", "_ref": "pages/" + page["do_objectID"]}]}
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("document.json", json.dumps(doc)); z.writestr("meta.json", json.dumps({"version": 146, "app": "com.bohemiancoding.sketch3"}))
        z.writestr("user.json", "{}"); z.writestr("pages/%s.json" % page["do_objectID"], json.dumps(page))
main(*sys.argv[1:4])
