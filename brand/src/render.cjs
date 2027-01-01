// node render.cjs scale in.svg,out.(png|pdf),width,height ...   (needs Playwright)
const fs = require('fs');
const { chromium } = require('playwright');
(async () => {
  const [, , scale, ...jobs] = process.argv;
  const browser = await chromium.launch();
  for (const job of jobs) {
    const [src, out, w, h] = job.split(',');
    const ctx = await browser.newContext({ viewport: { width: +w, height: +h }, deviceScaleFactor: +scale, reducedMotion: 'reduce' });
    const page = await ctx.newPage();
    await page.setContent(`<style>@page{margin:0}body{margin:0}svg{display:block;width:${w}px;height:${h}px}</style>` + fs.readFileSync(src, 'utf8'));
    if (out.endsWith('.pdf')) await page.pdf({ path: out, width: `${w}px`, height: `${h}px`, printBackground: true, pageRanges: '1' });
    else await page.screenshot({ path: out, omitBackground: true });
    await ctx.close();
  }
  await browser.close();
})();
