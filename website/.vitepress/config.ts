import { defineConfig } from "vitepress";
import type { HeadConfig } from "vitepress";

// 站点配置：中英双语，默认中文（root = zh），英文在 /en/。
// 所有自定义代码仅位于 website/，对应用零依赖。
const repo = "https://github.com/wolveszhu/qiqi";
const siteUrl = "https://qiqi.bootai.work";

// 百度搜索资源平台「HTML标签验证」的 content 值：在 ziyuan.baidu.com 添加站点后获取。
// 百度统计代码只做流量统计，不能替代站点所有权验证（其导入验证方式已下线）；
// 百度会定期复查此标签，验证通过后请保留。留空则不输出，拿到 token 后填入并重新构建即可。
const baiduSiteVerification = "";

// 根据页面相对路径推导 clean URL 形式的 canonical / hreflang 地址。
function canonicalOf(relativePath: string): string {
  let p = relativePath.replace(/\.md$/, "");
  if (p === "index") return siteUrl + "/";
  if (p.endsWith("/index")) p = p.slice(0, -"index".length); // 保留末尾斜杠
  return siteUrl + "/" + p;
}

// 百度统计（百度 Tongji）异步接入片段。
const baiduTongji = `
var _hmt = _hmt || [];
(function() {
  var hm = document.createElement("script");
  hm.src = "https://hm.baidu.com/hm.js?49f999c8105c4751d5df6157c8deb064";
  var s = document.getElementsByTagName("script")[0];
  s.parentNode.insertBefore(hm, s);
})();
`;

// 结构化数据：SoftwareApplication（提升搜索引擎对「桌面应用」的理解与富媒体展示）。
const appJsonLd = JSON.stringify({
  "@context": "https://schema.org",
  "@graph": [
    {
      "@type": "WebSite",
      "@id": siteUrl + "/#website",
      url: siteUrl,
      name: "七七 · 桌面数字生命与 AI 桌宠",
      inLanguage: "zh-CN",
      publisher: { "@id": siteUrl + "/#organization" },
    },
    {
      "@type": "Organization",
      "@id": siteUrl + "/#organization",
      name: "qiqi",
      url: siteUrl,
    },
    {
      "@type": "SoftwareApplication",
      name: "七七 · 桌面数字生命",
      operatingSystem: "Windows",
      applicationCategory: "DesktopApplication",
      description:
        "七七是一款住在你桌面上的数字生命与 AI 桌宠：有性格、有记忆、有主动性，会主动找你说话，支持好感度进化、本地加密与双窗口桌宠。",
      url: siteUrl,
      offers: { "@type": "Offer", price: "0", priceCurrency: "CNY" },
      author: { "@id": siteUrl + "/#organization" },
    },
  ],
});

export default defineConfig({
  srcDir: "docs",
  title: "七七 · 桌面数字生命与 AI 桌宠",
  description:
    "七七是一款住在你桌面上的数字生命与 AI 桌宠：有性格、有记忆、有主动性，会主动找你说话，支持好感度进化、本地加密与双窗口桌宠。",
  lastUpdated: true,
  cleanUrls: true,
  appearance: false, // 果冻奶油风为浅色专属设计，关闭深浅切换
  head: [
    ["link", { rel: "icon", type: "image/png", href: "/logo.png" }],
    ["link", { rel: "preconnect", href: "https://fonts.googleapis.com" }],
    ["link", { rel: "preconnect", href: "https://fonts.gstatic.com", crossorigin: "" }],
    [
      "link",
      {
        href: "https://fonts.googleapis.com/css2?family=ZCOOL+QingKe+HuangYou&family=Noto+Sans+SC:wght@400;500;700;900&display=swap",
        rel: "stylesheet",
      },
    ],
    // ---- SEO 基础 ----
    [
      "meta",
      {
        name: "keywords",
        content:
          "七七,桌宠,桌面宠物,数字生命,AI桌宠,虚拟宠物,桌面伙伴,电脑桌宠,Windows桌宠,二次元桌宠,本地加密,好感度,记忆,主动互动,果冻物理,边缘吸附,贴边静默,划词翻译,自定义形象,Tauri,陪伴",
      },
    ],
    ["meta", { name: "application-name", content: "七七" }],
    ["meta", { name: "theme-color", content: "#FFF6E9" }],
    ["meta", { name: "robots", content: "index,follow,max-image-preview:large" }],
    ...(baiduSiteVerification
      ? ([
          ["meta", { name: "baidu-site-verification", content: baiduSiteVerification }],
        ] as HeadConfig[])
      : []),
    // ---- Open Graph ----
    ["meta", { property: "og:type", content: "website" }],
    ["meta", { property: "og:site_name", content: "七七 · 桌面数字生命" }],
    ["meta", { property: "og:title", content: "七七 · 桌面数字生命与 AI 桌宠" }],
    [
      "meta",
      {
        property: "og:description",
        content:
          "住在你桌面上的数字生命与 AI 桌宠：有性格、有记忆、有主动性，支持好感度进化、本地加密与双窗口桌宠。",
      },
    ],
    // 社交/搜索抓取器不会带上站点前缀，分享图必须是绝对 URL。
    ["meta", { property: "og:image", content: siteUrl + "/og.png" }],
    ["meta", { property: "og:locale", content: "zh_CN" }],
    ["meta", { property: "og:locale:alternate", content: "en_US" }],
    // ---- Twitter Card ----
    ["meta", { name: "twitter:card", content: "summary_large_image" }],
    ["meta", { name: "twitter:title", content: "七七 · 桌面数字生命与 AI 桌宠" }],
    [
      "meta",
      {
        name: "twitter:description",
        content:
          "住在你桌面上的数字生命与 AI 桌宠：有性格、有记忆、有主动性，支持好感度进化、本地加密与双窗口桌宠。",
      },
    ],
    ["meta", { name: "twitter:image", content: siteUrl + "/og.png" }],
    // ---- 结构化数据 ----
    ["script", { type: "application/ld+json" }, appJsonLd],
    // ---- 百度统计 ----
    ["script", {}, baiduTongji],
  ],
  // 按页面动态生成 canonical / og:url / hreflang 交替链接（双语 SEO 关键项）。
  // 只返回本页新增项：VitePress 会与站点级 head 合并，若把 ctx.head 整体返回，
  // 全局标签会在最终 HTML 里出现两次（旧构建里 canonical / og 标签重复即此原因）。
  transformHead: (ctx) => {
    const rel: string = ctx.pageData?.filePathRelative || ctx.page || "";
    const url = canonicalOf(rel);

    const altPath = rel.startsWith("en/")
      ? rel.replace(/^en\//, "")
      : rel === "index.md"
        ? "en/index.md"
        : "en/" + rel;
    const altUrl = canonicalOf(altPath);

    const head: HeadConfig[] = [
      ["link", { rel: "canonical", href: url }],
      ["meta", { property: "og:url", content: url }],
      ["link", { rel: "alternate", hreflang: "en", href: altUrl }],
      ["link", { rel: "alternate", hreflang: "zh-CN", href: url }],
    ];
    return head;
  },
  locales: {
    root: {
      label: "简体中文",
      lang: "zh-CN",
      themeConfig: {
        nav: [
          { text: "首页", link: "/" },
          { text: "功能", link: "/features" },
          { text: "下载", link: "/download" },
          { text: "更新日志", link: "/changelog" },
          { text: "常见问题", link: "/faq" },
          { text: "隐私与关于", link: "/privacy" },
        ],
        sidebar: false,
        footer: {
          message: "基于 Tauri 2 构建 · 用户数据全程本地 SQLCipher 加密",
          copyright:
            'Copyright © 2026 qiqi<br><a href="https://beian.miit.gov.cn/" target="_blank" rel="noopener">浙ICP备2026060710号-1</a> · 友情链接：<a href="https://www.bootai.work/" target="_blank" rel="noopener">AI应用市场</a>',
        },
        docFooter: { prev: "上一篇", next: "下一篇" },
        outline: { label: "本页目录" },
        lastUpdatedText: "最后更新",
        darkModeSwitchLabel: "主题",
        sidebarMenuLabel: "菜单",
        returnToTopLabel: "回到顶部",
        langMenuLabel: "语言",
      },
    },
    en: {
      label: "English",
      lang: "en-US",
      link: "/en/",
      themeConfig: {
        nav: [
          { text: "Home", link: "/en/" },
          { text: "Features", link: "/en/features" },
          { text: "Download", link: "/en/download" },
          { text: "Changelog", link: "/en/changelog" },
          { text: "FAQ", link: "/en/faq" },
          { text: "Privacy", link: "/en/privacy" },
        ],
        sidebar: false,
        footer: {
          message: "Built with Tauri 2 · Your data is encrypted locally with SQLCipher",
          copyright:
            'Copyright © 2026 qiqi<br><a href="https://beian.miit.gov.cn/" target="_blank" rel="noopener">浙ICP备2026060710号-1</a> · Friend link: <a href="https://www.bootai.work/" target="_blank" rel="noopener">AI应用市场</a>',
        },
        docFooter: { prev: "Previous", next: "Next" },
        outline: { label: "On this page" },
        lastUpdatedText: "Last updated",
        sidebarMenuLabel: "Menu",
        returnToTopLabel: "Back to top",
        langMenuLabel: "Language",
      },
    },
  },
  themeConfig: {
    logo: "/logo.png",
    socialLinks: [{ icon: "github", link: repo }],
    search: false,
    externalLinkIcon: true,
  },
});
