mathtype-rs for macOS（Apple Silicon）
======================================

解压后得到 mathtype-rs 可执行文件，既是图形编辑器也是命令行工具。放进 PATH：

    sudo mkdir -p /usr/local/bin
    sudo cp mathtype-rs /usr/local/bin/
    mathtype-rs --version

不带参数运行打开图形编辑器，命令行用法看 `mathtype-rs --help`。

安装 LibreOffice 扩展（要求 LibreOffice 7.0 及以上，带 Python 脚本支持）：

    /Applications/LibreOffice.app/Contents/MacOS/unopkg add \
        apps/libreoffice-addin/mathtype-rs-libreoffice-addin.oxt

扩展按需启动本地转换桥。桥不查 PATH，按用户数据目录的 install.json 找编辑器，
装完可执行文件后写一次（XDG_DATA_HOME 设为绝对路径时用它替换
~/.local/share）：

    mkdir -p "${XDG_DATA_HOME:-$HOME/.local/share}/mathtype-rs"
    printf '{"editor":"/usr/local/bin/mathtype-rs"}\n' \
        > "${XDG_DATA_HOME:-$HOME/.local/share}/mathtype-rs/install.json"

产物未做代码签名与公证。首次运行被 Gatekeeper 拦下时，右键图标选“打开”，或执行：

    xattr -d com.apple.quarantine mathtype-rs

范围说明：WPS for Mac 的 JS 加载项入口尚未验证，包里不带 WPS 加载项。
Word for Mac 不支持 COM 加载项，Word 加载项与 OLE 对象服务器不在 macOS 范围内。
