# LibreOffice 加载项

LibreOffice Writer 里插入与编辑 mathtype-rs 公式的扩展。加载项只是薄适配层：取文档上下文、提供菜单入口、把结果写回文档；转换、渲染、编辑全部由核心完成（ADR 0002）。公式以 LibreOffice Math 原生嵌入对象落盘，内容经 Presentation MathML 进出：插入方向 MathML 经 LibreOffice 自己的导入过滤器进入 Math 对象，编辑方向对象经导出过滤器交回桥（ADR 0003 确定 Linux 上不做进程内对象激活）。

## 依赖

- LibreOffice 7.0 及以上，含 Math 组件（`libreoffice-math`）
- Python 脚本支持：Debian/Ubuntu 装 `python3-uno` 与 `libreoffice-script-provider-python`
- 本地转换桥：`mathtype-rs --serve 8760`（应用自带命令行与回环 HTTP，见 `apps/mathtype`）

## 安装

1. 构建扩展包：

   ```bash
   python3 build_oxt.py
   ```

2. 在 LibreOffice 的工具、扩展管理器里安装 `dist/mathtype-rs-libreoffice-addin.oxt`，或用命令行：

   ```bash
   unopkg add dist/mathtype-rs-libreoffice-addin.oxt
   ```

3. 启动转换桥：

   ```bash
   mathtype-rs --serve 8760
   ```

卸载用扩展管理器或 `unopkg remove org.cislunarspace.mathtyper.addin`。

## 使用

Writer 的「工具」菜单里有 mathtype-rs 子菜单：

- 插入公式：打开 mathtype-rs 编辑器，保存后在光标处插入公式对象；取消则不插入。
- 编辑公式：选中一个公式对象（或把光标停在其旁边）后执行，编辑器带回原公式，保存后对象更新；取消则对象不变。

桥未运行时命令会提示 `无法连接本地转换服务 http://127.0.0.1:8760`，先运行桥再重试。

## 测试

```bash
python3 -m unittest discover -s apps/libreoffice-addin/tests -p "test_*.py"
```

纯逻辑测试只要 python3；UNO 测试需要 `soffice` 与 `python3-uno`，缺哪个会显式跳过哪一类。详见 `docs/testing.md`。

## 已知限制

- `unopkg add` 在部分环境注册 Python 脚本包会失败（报「启用时出错」）。扩展管理器的图形界面安装不受影响；命令行安装失败时改用图形界面。
- 只面向 Writer 的插入与编辑。文档里已有 MathType 公式的批量转换、公式编号与交叉引用不在本加载项范围内。
