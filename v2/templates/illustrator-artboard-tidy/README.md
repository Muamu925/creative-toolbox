# Illustrator 画板规范命名与清单（host-script 模板）

示范如何在创作工具箱 v2 中封装 Adobe ExtendScript（`.jsx`）脚本：
- 清单声明 `kind: "host-script"`、`permissions: ["host.illustrator", "fs.read"]` 与 `action.script_entry`；
- 脚本本体 `scripts/artboard-tidy.jsx` 也可直接通过 Illustrator 的「文件 → 脚本 → 其他脚本」独立运行测试。
