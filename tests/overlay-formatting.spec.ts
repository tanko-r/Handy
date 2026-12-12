import { test, expect } from "@playwright/test";

test.use({ launchOptions: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE
  ? { executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE } : {} });

test("recording bubble offers finish-and-format without clipping or duplicate dispatch", async ({ page }) => {
  await page.route("**/src/overlay/index.html", async (route) => {
    const response = await route.fetch();
    let html = await response.text();
    html = html.replace(/<script type="module" src="[^\"]*main.tsx"><\/script>/, "");
    html = html.replace("</head>", `<script type="module">
      import {mockIPC, mockWindows} from '/node_modules/@tauri-apps/api/mocks.js';
      import {emit} from '/node_modules/@tauri-apps/api/event.js';
      window.__TAURI_OS_PLUGIN_INTERNALS__ = {platform:'windows',family:'windows',arch:'x86_64',type:'windows',version:'test'};
      window.overlayCommands=[];
      window.overlayFormatting=true;
      mockIPC((cmd)=>{
        window.overlayCommands.push(cmd);
        if(cmd==='get_app_settings') return {app_language:'en-US',theme:'dark',overlay_position:'bottom',post_process_enabled:window.overlayFormatting};
        return null;
      },{shouldMockEvents:true});
      mockWindows('recording_overlay');
      window.overlayEmit=emit;
      await import('/src/overlay/main.tsx');
    </script></head>`);
    await route.fulfill({response,body:html});
  });
  await page.goto("/src/overlay/index.html");
  await page.waitForFunction(() => typeof (window as any).overlayEmit === "function");
  const show = async (state: string) => page.evaluate(async (value) => {
    await (window as any).overlayEmit("show-overlay", value);
    await (window as any).overlayEmit("recording-ready", null);
  }, state);
  await expect(async () => {
    await show("recording");
    await expect(page.getByRole("button", { name: "Finish recording and format", exact: true })).toBeVisible();
  }).toPass();
  const button = page.getByRole("button", { name: "Finish recording and format", exact: true });
  const bounds = await button.boundingBox();
  const card = await page.locator(".scard").boundingBox();
  expect(bounds && card && bounds.x >= card.x && bounds.x + bounds.width <= card.x + card.width).toBeTruthy();
  await page.screenshot({path:"../handy-v5-bubble.png"});
  await button.click();
  await expect(button).toBeDisabled();
  const invoked = await page.evaluate(() => (window as any).overlayCommands.filter((c: string) => c === "finish_and_format_recording"));
  expect(invoked).toHaveLength(1);
  await show("transcribing");
  await expect(button).toHaveCount(0);
  await page.evaluate(() => { (window as any).overlayFormatting=false; });
  await show("recording");
  await expect(button).toHaveCount(0);
});
