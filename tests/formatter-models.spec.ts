import { test, expect } from "@playwright/test";
test.use({ launchOptions: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE ? { executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE } : {} });
test("offline formatter scans models and saves the selected filename", async ({ page }) => {
  await page.goto("/tests/formatter-settings.html");
  await expect(page.getByText("Runs offline using a GGUF", {exact:false}).first()).toBeVisible();
  await expect.poll(() => page.evaluate(() => (window as any).formatterCommands.filter((x: any) => x.cmd === "fetch_post_process_models").length)).toBeGreaterThan(0);
  const model = page.getByRole("combobox");
  await model.click();
  await page.getByText("qwen35-0.8b-muesli-v15-Q8_0.gguf", {exact:true}).click();
  await expect.poll(() => page.evaluate(() => (window as any).formatterCommands.filter((x: any) => x.cmd === "change_post_process_model_setting").at(-1)?.args.model)).toBe("qwen35-0.8b-muesli-v15-Q8_0.gguf");
  await model.click();
  await page.getByText("lfm3-1.7b-muesli-v15-Q8_0.gguf", {exact:true}).click();
  await expect.poll(() => page.evaluate(() => (window as any).formatterCommands.filter((x: any) => x.cmd === "change_post_process_model_setting").at(-1)?.args.model)).toBe("lfm3-1.7b-muesli-v15-Q8_0.gguf");
  await expect(page.getByText("API Key", {exact:true})).toHaveCount(0);
  await page.getByRole("button", {name:"Refresh models"}).click();
  await expect.poll(() => page.evaluate(() => (window as any).formatterCommands.filter((x: any) => x.cmd === "fetch_post_process_models").length)).toBeGreaterThan(1);
  await page.screenshot({path:"../handy-v6-formatter-models.png"});
});
