import { execFileSync } from "node:child_process";
import { readdirSync, statSync, writeFileSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

/**
 * 根据 docs/ 下的 Markdown 页面生成 sitemap.xml。
 * lastmod 取每个页面最后一次提交的日期（git 权威），未纳入 git 时回退到文件修改时间，
 * 避免手工维护的 sitemap 长期停留在旧日期、误导搜索引擎的抓取优先级。
 */
const siteUrl = "https://qiqi.bootai.work";
const rootDir = fileURLToPath(new URL("..", import.meta.url));
const docsDir = join(rootDir, "docs");
const outputFile = join(docsDir, "public", "sitemap.xml");

// 权重与更新频率：与页面重要性一致，英文页权重略低于中文原页。
const pageMeta = {
  index: { priority: 1.0, changefreq: "weekly" },
  features: { priority: 0.9, changefreq: "weekly" },
  download: { priority: 0.8, changefreq: "weekly" },
  changelog: { priority: 0.6, changefreq: "weekly" },
  faq: { priority: 0.6, changefreq: "monthly" },
  privacy: { priority: 0.5, changefreq: "monthly" },
};

/**
 * 读取页面最后一次提交日期；无 git 记录时回退到文件 mtime。
 * @param {string} relPath - 相对 docs 目录的 POSIX 风格路径
 * @returns {string} YYYY-MM-DD 格式的日期
 */
function lastModified(relPath) {
  const opts = { cwd: rootDir, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] };
  try {
    // 有未提交改动时内容比最后一次提交更新，直接用当天日期。
    const dirty = execFileSync(
      "git",
      ["status", "--porcelain", "--", `docs/${relPath}`],
      opts,
    ).trim();
    if (dirty) return new Date().toISOString().slice(0, 10);
    const date = execFileSync(
      "git",
      ["log", "-1", "--format=%cs", "--", `docs/${relPath}`],
      opts,
    ).trim();
    if (/^\d{4}-\d{2}-\d{2}$/.test(date)) return date;
  } catch {
    // 未初始化 git 或无提交记录时走 mtime 回退。
  }
  return new Date(statSync(join(docsDir, relPath)).mtimeMs).toISOString().slice(0, 10);
}

/**
 * 递归收集需要收录的 Markdown 页面，跳过 public 资源目录。
 * @param {string} dir - 当前扫描目录
 * @returns {string[]} 相对 docs 目录的 POSIX 风格路径
 */
function collectPages(dir) {
  const pages = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.name.startsWith(".")) continue;
    const abs = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (dir === docsDir && entry.name === "public") continue;
      pages.push(...collectPages(abs));
    } else if (entry.name.endsWith(".md")) {
      pages.push(relative(docsDir, abs).split(sep).join("/"));
    }
  }
  return pages;
}

/**
 * 将 clean URL 路径映射为站点绝对路径，与 VitePress cleanUrls 输出一致。
 * @param {string} withoutExt - 去掉 .md 后缀的相对路径
 * @returns {string} 以 / 开头的页面路径
 */
function pathOf(withoutExt) {
  if (withoutExt === "index") return "/";
  if (withoutExt.endsWith("/index")) return "/" + withoutExt.slice(0, -"index".length);
  return "/" + withoutExt;
}

const pages = collectPages(docsDir)
  .map((rel) => {
    const isEn = rel.startsWith("en/");
    const withoutExt = rel.replace(/\.md$/, "");
    const zhKey = isEn ? withoutExt.slice(3) : withoutExt;
    const path = pathOf(withoutExt);
    const zhPath = pathOf(zhKey);
    const meta = pageMeta[zhKey] ?? { priority: 0.5, changefreq: "monthly" };
    return {
      isEn,
      zhKey,
      loc: siteUrl + path,
      lastmod: lastModified(rel),
      changefreq: meta.changefreq,
      priority: isEn ? (meta.priority * 0.9).toFixed(1) : meta.priority.toFixed(1),
      alternates: isEn
        ? [
            { hreflang: "en", href: siteUrl + path },
            { hreflang: "zh-CN", href: siteUrl + zhPath },
          ]
        : [
            { hreflang: "zh-CN", href: siteUrl + path },
            { hreflang: "en", href: siteUrl + "/en" + (zhPath === "/" ? "/" : zhPath) },
          ],
    };
  })
  .sort((a, b) => {
    if (a.isEn !== b.isEn) return a.isEn ? 1 : -1;
    return (
      Object.keys(pageMeta).indexOf(a.zhKey) - Object.keys(pageMeta).indexOf(b.zhKey)
    );
  });

const lines = [
  '<?xml version="1.0" encoding="UTF-8"?>',
  '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">',
  ...pages.flatMap((p) => [
    "  <url>",
    `    <loc>${p.loc}</loc>`,
    `    <lastmod>${p.lastmod}</lastmod>`,
    `    <changefreq>${p.changefreq}</changefreq>`,
    `    <priority>${p.priority}</priority>`,
    ...p.alternates.map(
      (a) =>
        `    <xhtml:link rel="alternate" hreflang="${a.hreflang}" href="${a.href}"/>`,
    ),
    "  </url>",
  ]),
  "</urlset>",
  "",
];

writeFileSync(outputFile, lines.join("\n"), "utf8");
console.log(`sitemap.xml generated: ${pages.length} URLs (${outputFile})`);
