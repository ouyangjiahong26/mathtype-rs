# 验证

提交前跑三条命令，CI 在 Linux 运行器上跑同一套，警告即失败：

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

单个 crate 自带测试，可以只跑它：

```bash
cargo test -p mt-core
```

## 外部依赖

测试包含与 LibreOffice 的交叉验证：`mt-docx`、`mt-html` 把生成的文档交给 `soffice` 打开并回读，`mt-render` 的 EMF 输出同样用它校验。跑完整测试需要 `soffice`，Debian 与 Ubuntu 上装 `libreoffice-writer`、`libreoffice-draw`、`libreoffice-math`。

`apps/word-addin` 与 `apps/ole-server` 的编译与 lint 不在 CI 里，这两个 crate 要在本地用 Windows 工具链补跑。

## 宿主加载项测试

`apps/libreoffice-addin` 的测试用 python3 的 unittest 发现器跑：

```bash
PYTHONPATH=apps/libreoffice-addin/extension/pythonpath python3 -m unittest discover -s apps/libreoffice-addin/tests -p "test_*.py"
```

纯逻辑测试（桥客户端、命令编排、MathML 归一化、打包）只要 python3 就能跑；UNO 测试（胶水、保真度、入口脚本）还需要 `soffice` 与 `python3-uno`，缺哪个就显式跳过哪一类。保真度测试还需要 `mathtype-rs` 二进制，测试会先用 cargo 构建它。CI 镜像目前没有 `python3-uno`，UNO 测试在流水线里跳过，补包方式见 `ci/README.md`。
