/**
 * Exercises the overlay in representative dark and light host backgrounds,
 * capturing visual evidence that the compact tracker remains readable.
 * Made by Heavymask — https://heavymask.com
 */
import { expect, test } from "@playwright/test";
import fs from "node:fs/promises";

const state = {
  status: "ready",
  snapshot: {
    quotaGroups: [
      {
        id: "codex",
        name: "Codex",
        primary: true,
        planType: "ChatGPT",
        windows: [
          {
            key: "primary",
            label: "5-hour allowance",
            usedPercent: 28,
            remainingPercent: 72,
            windowDurationMins: 300,
            resetsAt: Math.floor(Date.now() / 1000) + 7_200,
          },
          {
            key: "weekly",
            label: "Weekly allowance",
            usedPercent: 43,
            remainingPercent: 57,
            windowDurationMins: 10_080,
            resetsAt: Math.floor(Date.now() / 1000) + 345_600,
          },
        ],
      },
    ],
    tokenActivity: { todayTokens: "415000", lifetimeTokens: "18450000", peakDailyTokens: "1270000" },
    credits: { hasCredits: true, unlimited: false, balance: "12.50", spendControlReached: false, individualLimit: null },
    updatedAt: Math.floor(Date.now() / 1000),
    stale: false,
  },
  message: null,
  codexVersion: "0.1.0",
  codexPath: "C:\\Users\\Example\\AppData\\Local\\Codex\\codex.exe",
  autostartEnabled: true,
  expanded: false,
  updating: false,
  refreshIntervalSecs: 60,
  checkpointPercentages: [50, 20, 10],
  checkpointNotification: null,
};

const backdrops = [
  "#fff",
  "#000",
  "#ff25c6",
  "#00ff81",
  "repeating-conic-gradient(#000 0 25%, #fff 0 50%) 0 / 12px 12px",
];

function contrast(left: string, right: string) {
  const luminance = (color: string) => {
    const rgb = color.match(/[\d.]+/g)?.slice(0, 3).map(Number) ?? [];
    return rgb.reduce((sum, channel, index) => {
      const value = channel / 255;
      const linear = value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
      return sum + linear * [0.2126, 0.7152, 0.0722][index];
    }, 0);
  };
  const levels = [luminance(left), luminance(right)].sort((a, b) => b - a);
  return (levels[0] + 0.05) / (levels[1] + 0.05);
}

test.beforeAll(async () => {
  await fs.mkdir("artifacts/playwright", { recursive: true });
});

test.describe("overlay appearance", () => {
  for (const scenario of [
    { mode: "dark", background: "#090d18" },
    { mode: "light", background: "#f5f7fb" },
  ] as const) {
    test(`${scenario.mode} host background keeps the popup readable`, async ({ page }) => {
      await page.addInitScript(({ appState, theme }) => {
        window.localStorage.setItem("codex-usage-overlay-theme", theme);
        window.localStorage.setItem("codex-usage-overlay-palette", "heavymask");
        let callbackId = 0;
        const callbacks = new Map<number, (event: unknown) => void>();
        const subscriptions = new Map<number, string>();
        (window as Window & {
          __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => void };
        }).__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => undefined };
        const tauriWindow = window as Window & {
          __TAURI_INTERNALS__: {
            metadata: { currentWindow: { label: string } };
            transformCallback: (callback: (event: unknown) => void) => number;
            unregisterCallback: () => void;
            invoke: (command: string, args?: { expanded?: boolean; handler?: number; event?: string; height?: number }) => Promise<unknown>;
          };
        };
        tauriWindow.__TAURI_INTERNALS__ = {
          metadata: { currentWindow: { label: "main" } },
          transformCallback: (callback) => {
            const id = ++callbackId;
            callbacks.set(id, callback);
            return id;
          },
          unregisterCallback: () => undefined,
          invoke: async (command, args) => {
            if (command === "get_app_state") return appState;
            if (command === "plugin:event|listen" && args?.handler !== undefined && args.event) {
              subscriptions.set(args.handler, args.event);
              return args.handler;
            }
            if (command === "get_update_state") {
              return { currentVersion: "0.2.0", status: "available", version: "0.2.1", bytes: 0, size: null, message: null };
            }
            if (command === "get_activity") {
              return { ready: true, partial: false, hasMore: false, turns: [{
                id: "fixture", startedAt: Math.floor(Date.now() / 1000), project: "example",
                prompt: "Review a fixture", status: "completed", partial: false, total: "9007199254740993", requestCount: 1,
                fiveHourPercent: 2.5, weeklyPercent: null,
              }] };
            }
            if (command === "get_turn_requests") {
              return [{ atMs: Date.now(), model: "fixture-model", agent: false, total: "9007199254740993",
                input: "9007199254740990", cachedInput: "0", output: "3", reasoningOutput: "2" }];
            }
            if (command === "install_update") {
              document.documentElement.dataset.updateClicked = "true";
            }
            if (command === "set_overlay_height") {
              document.documentElement.dataset.fitHeight = String(args?.height);
            }
            if (command === "set_overlay_expanded") {
              appState.expanded = Boolean(args?.expanded);
              callbacks.forEach((callback, id) => {
                if (subscriptions.get(id) === "usage-state-changed") {
                  callback({ event: "usage-state-changed", id, payload: appState });
                }
              });
            }
            return null;
          },
        };
      }, { appState: state, theme: scenario.mode });

      await page.goto("/");
      await page.evaluate((background) => {
        document.documentElement.style.background = background;
        document.body.style.background = background;
      }, scenario.background);

      const shell = page.locator(".overlay-shell");
      await expect(shell).toHaveClass(new RegExp(`theme-${scenario.mode}`));
      await expect(page.getByRole("heading", { name: "Codex Tracker" })).toBeVisible();
      await expect(page.locator(".hm-mark img")).toHaveAttribute("src", /heavymask-sammy/);
      await expect(page.getByText("Made by")).toHaveCount(0);

      await page.getByRole("button", { name: "Show token activity and settings" }).click();
      await expect(page.getByRole("button", { name: "Overview" })).toBeFocused();
      const getFitHeight = () => page.locator("html").getAttribute("data-fit-height").then(Number);
      await expect.poll(getFitHeight).toBeGreaterThan(180);
      const overviewHeight = await getFitHeight();
      expect(overviewHeight).toBeLessThan(420);
      await page.getByRole("button", { name: "Activity" }).click();
      await expect(page.getByText("2.5%", { exact: true })).toBeVisible();
      await expect(page.getByText("Unavailable", { exact: true })).toBeVisible();
      const activityHeight = await getFitHeight();
      await page.getByText("Review a fixture").click();
      await expect(page.getByText("fixture-model")).toBeVisible();
      await expect.poll(getFitHeight).toBeGreaterThan(activityHeight);
      await expect(page.getByText(BigInt("9007199254740990").toLocaleString())).toBeVisible();
      await page.getByRole("button", { name: /Settings/ }).click();
      await expect.poll(getFitHeight).toBeGreaterThan(overviewHeight);
      await page.getByRole("button", { name: "Overview" }).click();
      await expect.poll(getFitHeight).toBe(overviewHeight);
      await page.getByRole("button", { name: /Settings/ }).click();
      await expect(page.getByRole("region", { name: "Extended settings" })).toBeVisible();
      await expect(page.getByText("Made by")).toBeVisible();
      await page.getByRole("button", { name: "Open HeavyMask website" }).click();
      await expect(page.getByRole("button", { name: "Open HeavyMask website" })).toBeVisible();
      await expect(page.locator("html")).not.toHaveAttribute("data-update-clicked");
      await page.getByRole("button", { name: "Update", exact: true }).click();
      await expect(page.locator("html")).toHaveAttribute("data-update-clicked", "true");

      const themeBarBackgrounds = new Set<string>();
      const themePercentageText = new Set<string>();
      for (const theme of ["HeavyMask", "Ocean", "Orchid", "Ember", "Forest"]) {
        await page.getByRole("button", { name: `Select ${theme} theme` }).click();
        await expect(shell).toHaveClass(new RegExp(`palette-${theme.toLowerCase()}`));
        const settings = page.getByRole("button", { name: /Settings/ });
        for (const background of backdrops) {
          await page.evaluate((background) => { document.body.style.background = background; }, background);
          const colors = await page.locator(".overlay-card").evaluate((element) => {
            const card = getComputedStyle(element);
            const title = getComputedStyle(element.querySelector("h1")!);
            const status = getComputedStyle(element.querySelector(".brand p")!);
            const samples = document.createElement("span");
            samples.style.color = "var(--accent)";
            element.append(samples);
            const focus = getComputedStyle(samples).color;
            samples.remove();
            return { surface: card.backgroundColor, layer: card.backgroundImage, title: title.color, status: status.color, focus };
          });
          expect(colors.surface).toMatch(/^rgb\(/);
          expect(colors.layer).toBe("none");
          expect(contrast(colors.title, colors.surface)).toBeGreaterThanOrEqual(4.5);
          expect(contrast(colors.status, colors.surface)).toBeGreaterThanOrEqual(4.5);
          expect(contrast(colors.focus, colors.surface)).toBeGreaterThanOrEqual(3);
        }
        await settings.click();
        await page.getByRole("button", { name: "Overview" }).click();
        const barStyle = await page.locator(".progress-fill").first().evaluate((element) => {
          const computed = getComputedStyle(element);
          return { backgroundImage: computed.backgroundImage, color: computed.color };
        });
        expect(barStyle.backgroundImage).toContain("linear-gradient");
        themeBarBackgrounds.add(`${barStyle.backgroundImage}|${barStyle.color}`);
        const percentageTextStyle = await page.locator(".meter-heading strong").first().evaluate((element) => {
          const computed = getComputedStyle(element);
          return `${computed.backgroundImage}|${computed.webkitTextFillColor}`;
        });
        expect(percentageTextStyle).toContain("linear-gradient");
        themePercentageText.add(percentageTextStyle);
        await page.evaluate((background) => { document.body.style.background = background; }, scenario.background);
        await page.screenshot({
          path: `artifacts/playwright/overlay-${scenario.mode}-${theme.toLowerCase()}.png`,
        });

        if (theme === "HeavyMask") {
          const heavyMaskColors = await shell.evaluate((element) => {
            const computed = getComputedStyle(element);
            return [
              computed.getPropertyValue("--accent-light").trim(),
              computed.getPropertyValue("--accent-alt-light").trim(),
              computed.getPropertyValue("--accent-dark").trim(),
              computed.getPropertyValue("--accent-alt-dark").trim(),
            ];
          });
          expect(heavyMaskColors[0]).toBe(heavyMaskColors[1]);
          expect(heavyMaskColors[2]).toBe(heavyMaskColors[3]);
        }
        await settings.click();
      }
      expect(themeBarBackgrounds.size).toBe(5);
      expect(themePercentageText.size).toBe(5);

      await page.getByRole("button", { name: "Select HeavyMask theme" }).click();
      await expect(shell).toHaveClass(/palette-heavymask/);

      const bounds = await page.locator(".overlay-card").boundingBox();
      expect(bounds).not.toBeNull();
      expect(bounds!.x).toBeGreaterThanOrEqual(0);
      expect(bounds!.y).toBeGreaterThanOrEqual(0);
      expect(bounds!.x + bounds!.width).toBeLessThanOrEqual(300);
      expect(bounds!.y + bounds!.height).toBeLessThanOrEqual(520);
      expect(await page.locator(".content").evaluate((element) => (element as HTMLElement).scrollWidth)).toBeLessThanOrEqual(
        await page.locator(".content").evaluate((element) => (element as HTMLElement).clientWidth),
      );
      expect(await page.locator(".content").evaluate((element) => (element as HTMLElement).scrollHeight)).toBeGreaterThanOrEqual(
        await page.locator(".content").evaluate((element) => (element as HTMLElement).clientHeight),
      );

      await page.screenshot({ path: `artifacts/playwright/overlay-${scenario.mode}.png` });
      await page.getByRole("button", { name: "Show less detail" }).focus();
      await page.keyboard.press("Enter");
      await expect(page.getByRole("button", { name: "Show token activity and settings" })).toBeFocused();
    });
  }
});
