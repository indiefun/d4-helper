# D4 Helper 静态站点

根目录 `wrangler.jsonc` 指向 `site/`。页面和截图随仓库发布，不需要构建前端或加载远程字体。可直接用浏览器打开 `site/index.html`。禁用脚本时，功能列表中的链接仍可打开完整截图。

## 发布检查

1. 用入门示例更新 `assets/starter.webp`，标出第一行的预览按钮和开关。用空白工作区或演示方案更新 `assets/workspace.webp`、`assets/sequence.webp`、`assets/recording.webp` 和 `assets/overlay.png`。不要使用个人方案、游戏截图或用户数据。
2. 发布时核对下载大小、内存实测条件、入门示例和网页演示是否相符。内存数字使用十进制 MB，取自 2.0.2 正式版 `--bench` 运行单个连按 F 示例（100 毫秒一次）的测试。启动 3 秒后每秒取一次进程工作集，20 次平均为 15,028,224 字节。测试不包括游戏、浮窗或编辑器。
3. 更新 `index.html` 中的版本、GitHub 下载地址、第三方加速地址和发布说明链接。使用明确的版本标签，避免预发布时下载到旧正式版。同步更新根目录 `RELEASE_NOTES.md`。
4. 在仓库根目录运行 `./tools/check-release.ps1`，检查资源引用、版本和下载文件名。用 `npx wrangler deploy --dry-run --outdir target/site-check` 检查部署包。
5. 先确认对应 GitHub Release 仅发布 `D4Helper.exe`，且官网首屏、下载区和第三方加速链接均指向该文件，再发布站点。不要把 `dist/` 或整个仓库设为静态资源目录。

## Cloudflare

Workers Builds 保持仓库根目录为工作目录，构建命令留空。生产部署命令为 `npx wrangler deploy`，预览分支可用 `npx wrangler versions upload`。Cloudflare Pages 直接选择 `site` 作为输出目录即可。
