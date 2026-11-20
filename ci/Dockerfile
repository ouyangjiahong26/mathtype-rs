# CI 镜像：rust 工具链加 clippy、rustfmt 与 LibreOffice，三条作业共用。
#
# 构建与推送命令、镜像版本与平台要求见 ci/README.md。
FROM rust:1.99.1

# 作业里不再执行 `rustup component add`，省掉每次运行从 static.rust-lang.org
# 下载组件的一到两分钟。
RUN rustup component add clippy rustfmt \
    && rustup component list --installed \
    && cargo clippy --version \
    && cargo fmt --version

RUN sed -i 's|http://deb.debian.org/debian-security|https://mirrors.aliyun.com/debian-security|g; s|http://deb.debian.org/debian|https://mirrors.aliyun.com/debian|g' /etc/apt/sources.list.d/debian.sources \
    && apt-get update \
    && apt-get install -y --no-install-recommends \
        libreoffice-writer=4:25.2.3-2+deb13u12 \
        libreoffice-draw=4:25.2.3-2+deb13u12 \
        libreoffice-math=4:25.2.3-2+deb13u12 \
    && rm -rf /var/lib/apt/lists/* /var/cache/apt/archives/*

# Writer 读 OMML 需要 libreoffice-math，缺了公式会降级成纯文本。
RUN soffice --version \
    && dpkg-query -W libreoffice-writer libreoffice-draw libreoffice-math
