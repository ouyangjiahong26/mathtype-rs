# CI 镜像：rust 工具链加 clippy、rustfmt、LibreOffice 与 Python UNO 桥，各作业共用。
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
        libreoffice-writer=4:26.8.3.1-0+deb13u1 \
        libreoffice-draw=4:26.8.3.1-0+deb13u1 \
        libreoffice-math=4:26.8.3.1-0+deb13u1 \
        python3-uno=4:26.8.3.1-0+deb13u1 \
        libreoffice-script-provider-python=4:26.8.3.1-0+deb13u1 \
    && rm -rf /var/lib/apt/lists/* /var/cache/apt/archives/*

# Writer 读 OMML 需要 libreoffice-math，缺了公式会降级成纯文本。加载项的 UNO 测试
# 需要 python3-uno，以及单独的 libreoffice-script-provider-python：只有前者时脚本
# URL 解析成空接口，unopkg 也装不上加载项包。
RUN soffice --version \
    && dpkg-query -W libreoffice-writer libreoffice-draw libreoffice-math \
        python3-uno libreoffice-script-provider-python \
    && python3 -c "import uno" \
    && test -f /usr/lib/libreoffice/program/services/scriptproviderforpython.rdb

# 预览字体：正版 Times New Roman、Arial、Courier New、Symbol、MT Extra 与宋体，
# 供字形对照图与其它预览产物使用。这些字体的许可不允许随仓库分发，构建时从
# ci/fonts/ 复制，该目录不入版本库，文件来源见 ci/README.md。
COPY ci/fonts/ /usr/share/fonts/truetype/mathtype/
# fc-match 找不到家族或样式时返回替代字体并以 0 退出，所以逐项比较解析出的
# 文件路径。基准字体、斜体、粗体、粗斜体各查一次，缺哪个文件就让构建失败。
RUN fc-cache -f \
    && for pair in \
         "Times New Roman:style=Regular:times.ttf" \
         "Times New Roman:style=Italic:timesi.ttf" \
         "Times New Roman:style=Bold:timesbd.ttf" \
         "Times New Roman:style=Bold Italic:timesbi.ttf" \
         "Arial:style=Regular:arial.ttf" \
         "Arial:style=Italic:ariali.ttf" \
         "Arial:style=Bold:arialbd.ttf" \
         "Arial:style=Bold Italic:arialbi.ttf" \
         "Courier New:cour.ttf" \
         "Symbol:symbol.ttf" \
         "MT Extra:mtextra.ttf" \
         "SimSun:simsun.ttc" \
       ; do \
         face="${pair%:*}"; \
         file="${pair##*:}"; \
         resolved=$(fc-match -f "%{file}" "$face"); \
         test "$resolved" = "/usr/share/fonts/truetype/mathtype/$file" \
           || { echo "missing preview face: $face resolved to $resolved, expected $file" >&2; exit 1; }; \
       done
