// Creative Toolbox v2 - Illustrator Artboard Tidy ExtendScript
// 按视觉行列顺序批量重命名画板，不改动文档中任何路径对象。
(function () {
  var PT_TO_MM = 25.4 / 72.0;

  function pad2(n) {
    return n < 10 ? "0" + n : String(n);
  }

  function run(options) {
    if (app.documents.length === 0) {
      alert("请先在 Illustrator 中打开目标文档。");
      return;
    }

    var doc = app.activeDocument;
    var prefix = (options && options.prefix) || "Artboard_";
    var includeMm = options && options.include_mm_size !== undefined ? options.include_mm_size : true;
    var rowTol = (options && options.row_tolerance_pt) || 24;

    var items = [];
    for (var i = 0; i < doc.artboards.length; i++) {
      var ab = doc.artboards[i];
      var rect = ab.artboardRect; // [left, top, right, bottom] (Illustrator Y 轴向上)
      items.push({
        index: i,
        artboard: ab,
        left: rect[0],
        top: rect[1],
        widthPt: Math.abs(rect[2] - rect[0]),
        heightPt: Math.abs(rect[1] - rect[3])
      });
    }

    // 视觉顺序：top 较大者更靠上，同行按 left 升序
    items.sort(function (a, b) {
      if (Math.abs(a.top - b.top) <= rowTol) {
        return a.left - b.left;
      }
      return b.top - a.top;
    });

    var summaryLines = [];
    for (var k = 0; k < items.length; k++) {
      var item = items[k];
      var wMm = Math.round(item.widthPt * PT_TO_MM);
      var hMm = Math.round(item.heightPt * PT_TO_MM);
      var nextName = prefix + pad2(k + 1) + (includeMm ? "_" + wMm + "x" + hMm + "mm" : "");
      item.artboard.name = nextName;
      summaryLines.push(nextName + " (" + Math.round(item.widthPt) + "x" + Math.round(item.heightPt) + " pt)");
    }

    alert("已规范重命名 " + items.length + " 个画板：\n\n" + summaryLines.join("\n"));
  }

  run(typeof CT_PLUGIN_CONFIG !== "undefined" ? CT_PLUGIN_CONFIG : null);
})();
