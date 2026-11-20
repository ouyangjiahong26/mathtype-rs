# CI 镜像

三条作业共用一个镜像。`fmt`、`clippy` 用镜像里的 `rustfmt`、`clippy` 组件，`test` 用 `soffice` 做文档交叉验证。

共享的 `rust` 镜像没有这些组件。作业里每次现装要从 `static.rust-lang.org` 下载一到两分钟，`deb.debian.org` 的 LibreOffice 依赖约 100 MB，装一次要二十多分钟。都预装进镜像后，作业只做编译与测试。

## 构建与推送

```sh
docker login registry.jihulab.com
docker build --platform linux/amd64 -f ci/Dockerfile -t registry.jihulab.com/cislunarspace/mathtype-rs/ci:libreoffice-25.2.3 .
docker push registry.jihulab.com/cislunarspace/mathtype-rs/ci:libreoffice-25.2.3
```

登录使用有 `write_registry` 权限的个人访问令牌。构建机需要 Linux amd64，当前 runner 是 amd64。`ci/Dockerfile` 的 apt 源指向 `mirrors.aliyun.com`，构建机需要能访问该镜像站。

镜像版本：基础镜像 `rust:1.99.1`，rustup 组件 `clippy`、`rustfmt` 随工具链版本走，三个 LibreOffice 包固定为 `4:25.2.3-2+deb13u12`。组件层放在 apt 层之前，改动 LibreOffice 版本时不必重下组件。

Debian 点发布更新后旧的包版本会从镜像站移走，重建会失败。此时在构建容器里用 `apt-cache policy libreoffice-writer` 取当前的候选版本，同步更新 `ci/Dockerfile` 的固定版本与本节的版本。上游 LibreOffice 版本变化时才需要新建镜像标签。

## 钉住摘要

标签可以被覆盖，三条作业按镜像摘要引用：

```sh
docker image inspect registry.jihulab.com/cislunarspace/mathtype-rs/ci:libreoffice-25.2.3 \
  --format '{{index .RepoDigests 0}}'
```

把输出的 `sha256:` 写入 `.gitlab-ci.yml` 的 `default.image`。重建镜像后更新摘要与上节版本，上游版本变化时再改标签。

## Runner

三条作业带 `mathtype-ci` 标签，只由本机注册的项目 runner 承接。配置在 `~/.config/gitlab-runner/mathtype-ci.toml`，由 systemd 用户单元 `gitlab-runner-mathtype.service` 拉起。

该 runner 的 `/cache` 挂命名卷 `mathtype-ci-cache`。组 runner 的 `/cache` 是每个并发槽位一个卷，缓存档案只落在槽位卷里，作业换到别的槽位就找不到，命中与否取决于调度。共享命名卷让所有槽位读写同一份缓存，缓存档案仍按项目与缓存键分目录存放。

runner 沿用组 runner 的 Docker 配置：镜像 `node:22-bookworm`、`ci-mtu` 网络、公共 DNS。没有这套配置时构建产物与网络行为会变。
