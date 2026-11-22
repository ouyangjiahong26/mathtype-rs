// 创建或更新标签对应的 GitLab Release。
// Release 已存在时更新名称、说明与附件链接，发布作业重跑不会因 409 中断。
// 用法：node create-release.mjs <API 地址> <项目 ID> <标签> <载荷文件>
// 令牌从环境变量 CI_JOB_TOKEN 读取，不出现在命令行参数里。

import { readFileSync } from "node:fs";

const [api, projectId, tag, payloadPath] = process.argv.slice(2);
const token = process.env.CI_JOB_TOKEN;
if (!api || !projectId || !tag || !payloadPath || !token) {
    console.error("用法：node create-release.mjs <API 地址> <项目 ID> <标签> <载荷文件>，并设置 CI_JOB_TOKEN");
    process.exit(2);
}

const payload = JSON.parse(readFileSync(payloadPath, "utf8"));
const headers = {
    "JOB-TOKEN": token,
    "Content-Type": "application/json",
};

async function request(url, options, action) {
    const response = await fetch(url, options);
    if (!response.ok) {
        const detail = await response.text();
        throw new Error(`${action} 失败：HTTP ${response.status} ${detail}`);
    }
    return response;
}

const releasesUrl = `${api}/projects/${projectId}/releases`;
const releaseUrl = `${releasesUrl}/${encodeURIComponent(tag)}`;
const existing = await fetch(releaseUrl, { headers });

if (existing.status === 404) {
    await request(releasesUrl, {
        method: "POST",
        headers,
        body: JSON.stringify(payload),
    }, "创建 Release");
    console.log(`Release ${tag} 已创建`);
} else if (!existing.ok) {
    const detail = await existing.text();
    throw new Error(`读取 Release 失败：HTTP ${existing.status} ${detail}`);
} else {
    const release = await existing.json();
    await request(releaseUrl, {
        method: "PUT",
        headers,
        body: JSON.stringify({ name: payload.name, description: payload.description }),
    }, "更新 Release");
    const links = release.assets?.links ?? [];
    for (const link of payload.assets.links) {
        const current = links.find((item) => item.name === link.name);
        if (current) {
            await request(`${releaseUrl}/assets/links/${current.id}`, {
                method: "PUT",
                headers,
                body: JSON.stringify(link),
            }, `更新附件 ${link.name}`);
        } else {
            await request(`${releaseUrl}/assets/links`, {
                method: "POST",
                headers,
                body: JSON.stringify(link),
            }, `添加附件 ${link.name}`);
        }
    }
    const wanted = new Set(payload.assets.links.map((link) => link.name));
    for (const current of links) {
        if (!wanted.has(current.name)) {
            await request(`${releaseUrl}/assets/links/${current.id}`, {
                method: "DELETE",
            }, `删除附件 ${current.name}`);
        }
    }
    console.log(`Release ${tag} 已更新`);
}
