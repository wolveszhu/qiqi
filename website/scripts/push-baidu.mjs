import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/**
 * 把 sitemap 中的 URL 主动推送给百度「普通收录」接口，缩短新链接被发现的时间。
 * 使用前先在百度搜索资源平台完成站点验证，并从「普通收录 → API提交」获取 token。
 * token 只从环境变量读取，不写入仓库、不打印到日志。
 */
const site = process.env.BAIDU_SITE || "qiqi.bootai.work";
const token = process.env.BAIDU_PUSH_TOKEN;
const sitemapPath = fileURLToPath(new URL("../docs/public/sitemap.xml", import.meta.url));

if (!token) {
  console.error(
    "缺少 BAIDU_PUSH_TOKEN：请登录 ziyuan.baidu.com → 普通收录 → API提交 获取 token 后重试。",
  );
  process.exit(1);
}

const xml = readFileSync(sitemapPath, "utf8");
const urls = [...xml.matchAll(/<loc>([^<]+)<\/loc>/g)].map((match) => match[1].trim());
if (urls.length === 0) {
  console.error("sitemap.xml 中没有可推送的 URL，请先运行 pnpm seo:sitemap。");
  process.exit(1);
}

const endpoint = `http://data.zz.baidu.com/urls?site=${encodeURIComponent(site)}&token=${encodeURIComponent(token)}`;

try {
  const response = await fetch(endpoint, {
    method: "POST",
    headers: { "Content-Type": "text/plain" },
    body: urls.join("\n"),
  });
  const text = await response.text();

  let data;
  try {
    data = JSON.parse(text);
  } catch {
    throw new Error(`百度返回了非 JSON 响应：${text.slice(0, 200)}`);
  }

  if (!response.ok || data.error) {
    throw new Error(`百度接口返回错误：${data.error ?? data.message ?? response.status}`);
  }

  console.log(
    `百度推送完成：成功 ${data.success ?? 0} 条，今日剩余 ${data.remain ?? "未知"} 条。`,
  );
  if (data.not_valid?.length) console.warn(`不合法的 URL：${data.not_valid.join(", ")}`);
  if (data.not_same_site?.length)
    console.warn(`非本站 URL：${data.not_same_site.join(", ")}`);
} catch (error) {
  // 错误信息里可能带出完整请求 URL（含 token），输出前统一脱敏。
  const message = String(error?.message ?? error)
    .split(token)
    .join("***");
  console.error(`百度推送失败：${message}`);
  process.exit(1);
}
