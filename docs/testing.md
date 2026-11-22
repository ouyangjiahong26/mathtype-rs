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
