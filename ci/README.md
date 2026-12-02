# CI 镜像

`fmt`、`clippy`、`test`、`test:addin-python` 共用这个镜像。`fmt`、`clippy` 用镜像里的 `rustfmt`、`clippy` 组件，`test` 用 `soffice` 做文档交叉验证，`test:addin-python` 用 `soffice` 与 `python3-uno` 跑 LibreOffice 加载项的 UNO 测试。发布构建与发布收尾用别的运行环境，见下文。

共享的 `rust` 镜像没有这些组件。作业里每次现装要从 `static.rust-lang.org` 下载一到两分钟，`deb.debian.org` 的 LibreOffice 依赖约 100 MB，装一次要二十多分钟。都预装进镜像后，作业只做编译与测试。

## 构建与推送

```sh
docker login registry.jihulab.com
docker build --platform linux/amd64 -f ci/Dockerfile -t registry.jihulab.com/cislunarspace/mathtype-rs/ci:libreoffice-26.8.3-fonts .
docker push registry.jihulab.com/cislunarspace/mathtype-rs/ci:libreoffice-26.8.3-fonts
```

登录使用有 `write_registry` 权限的个人访问令牌。构建机需要 Linux amd64，当前 runner 是 amd64。`ci/Dockerfile` 的 apt 源指向 `mirrors.aliyun.com`，构建机需要能访问该镜像站。

镜像版本：基础镜像 `rust:1.99.1`，rustup 组件 `clippy`、`rustfmt` 随工具链版本走，五个 LibreOffice 包固定为 `4:26.8.3.1-0+deb13u1`：`libreoffice-writer`、`libreoffice-draw`、`libreoffice-math`、`python3-uno`、`libreoffice-script-provider-python`。后两个供加载项的 UNO 测试，只有 `python3-uno` 时脚本 URL 会解析成空接口，`unopkg` 也装不上加载项包。组件层放在 apt 层之前，改动 LibreOffice 版本时不必重下组件。标签带 `-fonts` 的版本另含预览字体，字体进入镜像后不能靠改摘要之外的层复用，重建时保留后缀，方便区分。

`test:addin-python` 在容器里以 root 运行，而 `unopkg` 拒绝以 root 装进用户 profile，只接受 `--shared` 与 `--bundled`，共享安装的包又不在 Python 脚本提供器的包表里，绑定 URL 解析不出来。测试在这种情况下不跳过，改为借系统自带的 `nobody` 执行 `unopkg` 与 `soffice`，HOME 与 profile 放在交给它的临时目录，其余环境用当前用户。

Debian 点发布更新后旧的包版本会从镜像站移走，重建会失败。此时在构建容器里用 `apt-cache policy libreoffice-writer` 取当前的候选版本，同步更新 `ci/Dockerfile` 的固定版本与本节的版本。候选版本可能来自 `trixie-security` 而主仓库还停在旧版，两边混装会因依赖版本对不上而解不出，五个包取同一个来源的版本。上游 LibreOffice 版本变化时新建镜像标签。本次重建正是这样：`4:25.2.3-2+deb13u12` 已从主仓库移走，剩下 `4:25.2.3-2+deb13u9`，而安全仓库已到 `4:26.8.3.1-0+deb13u1`，跟随安全仓库升到 26.8。

## 预览字体

字形对照图与其它预览产物的字形来自正版字体。镜像构建时把它们从 `ci/fonts/` 复制进 `/usr/share/fonts/truetype/mathtype/`，再用 `fc-cache` 刷新 fontconfig 缓存。字体许可不允许随仓库分发，`ci/fonts/` 只提交一份说明，字体文件需要构建机自备。干净克隆直接构建会在自检处失败，先放入下面这些文件，文件名与 `mt-render` 的字体槽位表一致：

- `times.ttf`、`timesi.ttf`、`timesbd.ttf`、`timesbi.ttf`：Times New Roman 四种样式
- `arial.ttf`、`ariali.ttf`、`arialbd.ttf`、`arialbi.ttf`：Arial 四种样式
- `cour.ttf`、`symbol.ttf`、`simsun.ttc`：Courier New、Symbol、宋体
- `mtextra.ttf`：MathType 附带的 MT Extra

前 11 个文件来自本机的 Windows 字体目录，`mtextra.ttf` 来自 MathType 安装。字体只存在于私有 registry 的镜像层里，随镜像提供给有拉取权限的 runner，不进仓库，也不对外发布。Fences 与 Euclid 三个家族的字面同样在 MathType 安装里，目前没有放进镜像，用到它们的预览会回退到 Latin Modern Math。

构建后确认 fontconfig 认得新增的字体：

```sh
docker run --rm <镜像> fc-match "Times New Roman:style=Italic"
```

输出应为 `timesi.ttf: Times New Roman:style=Italic`。镜像构建末尾按解析出的文件路径逐项检查，Times New Roman 与 Arial 各查四种样式，另查 Courier New、Symbol、MT Extra、宋体。文件与预期不符时构建失败，并指出缺的是哪一个字面。

## 钉住摘要

标签可以被覆盖，共用该镜像的作业按摘要引用：

```sh
docker image inspect registry.jihulab.com/cislunarspace/mathtype-rs/ci:libreoffice-26.8.3-fonts \
  --format '{{index .RepoDigests 0}}'
```

把输出的 `sha256:` 写入 `.gitlab-ci.yml` 的 `.linux` 模板 `image`。重建镜像后更新摘要与上节版本，上游版本变化时再改标签。

## 发布构建镜像

`build-linux` 不用上面的 CI 镜像。CI 镜像基于 Debian 13，构建出的二进制要求 glibc 2.41，Ubuntu 24.04 与 Debian 12 都启动不了。发布构建改用 `rust:1-bookworm` 的摘要，Rust 版本同为 1.99.1，产物的 glibc 下限为 2.35。摘要与版本写在 `.gitlab-ci.yml` 的 `build-linux.image`。

`release` 用 `node:22-bookworm`，发布脚本只需要 bash、curl 与 node。

## crates.io 发布

标签流水线只构建两个平台的包并创建 GitLab Release，14 个库 crate 的 crates.io 发布仍在流水线之外手工执行。每轮发布在标签流水线全绿之后进行。执行机器需要一份 cargo 令牌，令牌所属账号是这些 crate 的所有者。

发布源取标签提交，不要直接从默认分支发布。流水线之外合入 `main` 的提交不在标签里，从它发布会让 crates.io 上的产物与 GitLab Release 指向不同提交。发布前检出标签并确认工作树干净，例如：

```sh
git switch --detach vX.Y.Z
test "$(git rev-parse HEAD)" = "$(git rev-parse 'vX.Y.Z^{commit}')"
test -z "$(git status --porcelain)"
```

`^{commit}` 把附注标签还原成它指向的提交，轻量标签则原样取到提交。两步校验都通过后再发布。

按依赖顺序逐个发布：

mt-core、mt-tex、mt-mtef、mt-omml、mt-docx、mt-layout、mt-mathml、mt-render、mt-style-preset、mt-batch、mt-numbering、mt-docx-layout、mt-edit、mt-html。

这个顺序里普通依赖与开发依赖都排在前面，后一个 crate 打包验证时前一个的版本已经可以从 crates.io 解析。每个 crate 先做 dry-run，通过后再发布：

```sh
cargo publish --dry-run -p <crate>
cargo publish -p <crate>
```

发布后核对 `https://crates.io/api/v1/crates/<crate>` 的 `max_version`。稀疏索引的记录在按名字分片的路径下，路径由 crate 名的前两个字符与第 3、4 个字符拼出，例如 `mt-core` 的地址是 `https://index.crates.io/mt/-c/mt-core`。确认下一个 crate 打包时能解析到新版本再继续。三个应用 crate（`mathtype-rs`、`mathtype-ole-server`、`mathtype-word-addin`）不发 crates.io。

上传超时先查 crates.io 上该版本是否已经落库。已落库就不重发，未落库再重试。重试前不跳过这个 crate，重试后仍失败就停下，报告失败命令与输出。

## crates.io yank

补丁版本携带了破坏性接口变化，或某个版本无法正常编译时，对该版本执行 yank：

```sh
cargo yank --version <版本> <crate>
```

yank 只影响新的解析，已有锁文件里的版本不变。执行后用 `https://crates.io/api/v1/crates/<crate>` 的 `versions[].yanked` 核对结果。0.3.1 到 0.3.2 就是这样处理的，0.3.1 的 14 个 crate 全部 yank，0.3.2 恢复源码兼容。

## Runner

Linux 作业带 `mathtype-ci` 标签，只由本机注册的项目 runner 承接。配置在 `~/.config/gitlab-runner/mathtype-ci.toml`，由 systemd 用户单元 `gitlab-runner-mathtype.service` 拉起。

该 runner 的 `/cache` 挂命名卷 `mathtype-ci-cache`。组 runner 的 `/cache` 是每个并发槽位一个卷，缓存档案只落在槽位卷里，作业换到别的槽位就找不到，命中与否取决于调度。共享命名卷让所有槽位读写同一份缓存，缓存档案仍按项目与缓存键分目录存放。

`target` 缓存的键带作业名与 `$CI_COMMIT_REF_SLUG`。同一 `Cargo.lock` 下不同分支的源码不同，共享一份 `target` 时 cargo 会按 mtime 把依赖判为 Fresh，把别分支的 `.rmeta` 带进编译，报缺字段或缺 match 分支（#197）。按分支分键后各分支自建产物，代价是缓存占用随分支数增长，旧分支的目录可手工删除，位置是卷内 `/cache/cislunarspace/mathtype-rs/` 下带分支后缀的目录。标签管线的缓存键取 tag 名，每个 tag 的作业都会冷编译一次，发布频率低，这个代价可以接受。

同一分支内也会过期，原因是缓存档案里产物的 mtime 与检出源文件的 mtime 先后不确定。产物带上一次构建的时间，源文件的时间取决于 runner 工作区里上次写入它的作业（检出只重写内容变了的文件）。源文件比产物旧时，cargo 把内容已变的包判为 Fresh，旧 rlib 被下游链接，下游报缺方法。#204 就是这样让 `main` 上 `849b35b` 的 `test` 作业在 `mathtype-rs` 编译阶段失败的：缓存里的 `mt_edit` 是 `55a2fc4` 的产物，`crates/mt-edit/src/lib.rs` 变了却没重编。

所以编译作业（`clippy`、`test`、`visual:palette`、`build-linux`）在构建前运行 `ci/clean-workspace-target.sh`，按 `cargo tree --workspace --depth 0` 列出的包逐个 `cargo clean --package`，dev 与 release 两个 profile 都删，只留第三方依赖。删除不依赖 mtime 的比较结果，内容变了就必然重编。`build-linux` 的归档步骤只核对 `--version` 与 GLIBC 符号版本，旧 rlib 链出的可执行文件会当作当前源码的产物通过，所以它同样要删。代价是每个作业重编 17 个 workspace 包，本地用同一份缓存档案运行时整条 `test` 约 24 秒、其中约 20 秒是这部分重编，相对第三方依赖的一次编译仍然小。

runner 沿用组 runner 的 Docker 配置：镜像 `node:22-bookworm`、`ci-mtu` 网络、公共 DNS。没有这套配置时构建产物与网络行为会变。

Windows 构建由组 runner `win-ci-vm` 承接，标签 `windows`，shell 执行器（Windows PowerShell 5.1），预装 cargo 与 git。作业用 `GIT_CLEAN_FLAGS` 在两次运行之间保留 `target` 与 `.cargo`。
