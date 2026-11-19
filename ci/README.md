# CI 测试镜像

`test` 作业调用 `soffice` 做文档交叉验证，镜像里预装 `libreoffice-writer`、`libreoffice-draw`、`libreoffice-math`。共享的 `rust` 镜像没有这些包，每次作业从 `deb.debian.org` 下载约 100 MB 依赖，当前耗时二十分钟以上。

## 构建与推送

```sh
docker login registry.jihulab.com
docker build --platform linux/amd64 -f ci/Dockerfile -t registry.jihulab.com/cislunarspace/mathtype-rs/ci:libreoffice-25.2.3 .
docker push registry.jihulab.com/cislunarspace/mathtype-rs/ci:libreoffice-25.2.3
```

登录使用有 `write_registry` 权限的个人访问令牌。构建机需要 Linux amd64，当前 runner 是 amd64。`ci/Dockerfile` 的 apt 源指向 `mirrors.aliyun.com`，构建机需要能访问该镜像站。

镜像版本：基础镜像 `rust:1.99.1`，三个 LibreOffice 包固定为 `4:25.2.3-2+deb13u12`。

Debian 点发布更新后旧的包版本会从镜像站移走，重建会失败。此时在构建容器里用 `apt-cache policy libreoffice-writer` 取当前的候选版本，同步更新 `ci/Dockerfile` 的固定版本与本节的版本。上游 LibreOffice 版本变化时才需要新建镜像标签。

## 钉住摘要

标签可以被覆盖，`test` 作业按镜像摘要引用：

```sh
docker image inspect registry.jihulab.com/cislunarspace/mathtype-rs/ci:libreoffice-25.2.3 \
  --format '{{index .RepoDigests 0}}'
```

把输出的 `sha256:` 写入 `.gitlab-ci.yml` 的 `test.image`。重建镜像后更新摘要与上节版本，上游版本变化时再改标签。
