// Browser smoke test for the exported Marble Jar web build.
//
// Usage: node scripts/smoke-web.mjs [DIST_DIR]
// Requires Playwright (imported as "playwright") with Chromium installed. The
// build is served under /marble-jar/ so asset paths match GitHub Pages.
import assert from "node:assert/strict";
import { readFile, stat } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, resolve, sep } from "node:path";

const root = resolve(process.argv[2] ?? "dist");
const base = "/marble-jar/";
const port = Number(process.env.PORT ?? 4173);
const mime = {
	".css": "text/css; charset=utf-8",
	".html": "text/html; charset=utf-8",
	".js": "text/javascript; charset=utf-8",
	".json": "application/json; charset=utf-8",
	".png": "image/png",
	".ttf": "font/ttf",
	".wasm": "application/wasm",
};

const server = createServer(async (req, res) => {
	try {
		const url = new URL(req.url ?? "/", "http://localhost");
		const pathname = decodeURIComponent(url.pathname);
		if (!pathname.startsWith(base)) throw new Error("outside base path");
		const relative = pathname.slice(base.length) || "index.html";
		const file = resolve(root, relative);
		if (!file.startsWith(root + sep)) throw new Error("bad path");
		const info = await stat(file);
		if (info.isDirectory()) throw new Error("directory");
		res.writeHead(200, {
			"cache-control": "no-store",
			"content-type": mime[extname(file)] ?? "application/octet-stream",
		});
		res.end(await readFile(file));
	} catch {
		res.writeHead(404);
		res.end("not found");
	}
});
await new Promise((done) => server.listen(port, "127.0.0.1", done));

// Allow CI (or a local checkout) to point at a Playwright install outside the repo.
const playwrightModule = process.env.PLAYWRIGHT_MODULE || "playwright";
const { chromium } = await import(playwrightModule);

const executablePath = process.env.CHROMIUM_PATH;
const gpuArgs =
	process.platform === "linux"
		? [
				"--enable-unsafe-swiftshader",
				"--enable-features=Vulkan",
				"--use-vulkan=swiftshader",
				"--use-angle=swiftshader",
				"--use-webgpu-adapter=swiftshader",
				"--ignore-gpu-blocklist",
			]
		: process.platform === "darwin"
			? ["--use-angle=metal"]
			: [];
const browser = await chromium.launch({
	executablePath: executablePath || undefined,
	headless: true,
	args: ["--enable-unsafe-webgpu", ...gpuArgs],
});

let failed = false;
try {
	const context = await browser.newContext({
		viewport: { width: 1180, height: 820 },
	});
	const page = await context.newPage();
	const errors = [];
	page.on("console", (msg) => {
		if (msg.type() === "error") errors.push(`console: ${msg.text()}`);
	});
	page.on("pageerror", (err) => errors.push(`pageerror: ${err.message}`));
	await page.addInitScript(() => {
		globalThis.RUNE_AUTOMATION = true;
	});

	const waitForApp = async () => {
		await page.waitForSelector("canvas[data-rune-canvas]", { timeout: 30000 });
		await page.waitForFunction(() => !document.querySelector("#status"), {
			timeout: 30000,
		});
	};

	await page.goto(`http://127.0.0.1:${port}${base}`, {
		waitUntil: "domcontentloaded",
	});
	await waitForApp();
	assert.equal(await page.title(), "Marble Jar");

	// Add a first person.
	await page.getByTestId("add-person-input").fill("Alex");
	await page.getByTestId("add-person-button").click();
	await page.getByTestId("person-row").waitFor({ timeout: 10000 });
	assert.equal(
		await page.getByTestId("person-row").getAttribute("aria-label"),
		"Alex, 0 of 20 marbles",
	);

	// Log through the quick composer.
	await page.getByTestId("composer-expand").click();
	await page.getByTestId("quick-reason").waitFor({ timeout: 10000 });
	await page.getByTestId("quick-reason").fill("Remembered the small thing");
	await page.getByTestId("quick-tag-Integrity").click();
	await page.getByTestId("quick-add").click();
	await page
		.getByText("Remembered the small thing")
		.first()
		.waitFor({ timeout: 10000 });
	await page.getByTestId("first-note-open").waitFor({ timeout: 10000 });

	// Prefs writes one JSON document under the fresh Rune key.
	const stored = await page.evaluate(() =>
		localStorage.getItem("rune.prefs.com.marblejar.app"),
	);
	assert.ok(
		stored?.includes("Remembered the small thing"),
		"ledger persisted to localStorage",
	);

	// Reload keeps the shelf.
	await page.reload({ waitUntil: "domcontentloaded" });
	await waitForApp();
	await page.getByTestId("person-row").waitFor({ timeout: 10000 });
	assert.equal(
		await page.getByTestId("person-row").getAttribute("aria-label"),
		"Alex, 1 of 20 marbles",
	);

	// Open the jar room via hash route.
	await page.getByTestId("person-row").click();
	await page.getByTestId("marble-reason").waitFor({ timeout: 10000 });
	await page.waitForFunction(() => location.hash.startsWith("#/person/"), {
		timeout: 5000,
	});
	await page.getByText("How the weeks read").waitFor({ timeout: 10000 });
	const roomUrl = page.url();

	// Log a second marble in the room.
	await page.getByTestId("marble-reason").fill("Kept the weekend plan");
	await page.getByTestId("braving-Reliability").click();
	await page.getByTestId("add-marble").click();
	await page
		.getByText("Kept the weekend plan")
		.first()
		.waitFor({ timeout: 10000 });
	await page.getByText("2 of 20 marbles").first().waitFor({ timeout: 10000 });

	// Reloading a deep link restores the jar room.
	await page.reload({ waitUntil: "domcontentloaded" });
	await waitForApp();
	await page.getByTestId("marble-reason").waitFor({ timeout: 10000 });
	assert.equal(page.url(), roomUrl);
	await page
		.getByText("Kept the weekend plan")
		.first()
		.waitFor({ timeout: 10000 });

	// In-app Back returns to the shelf hash.
	await page.getByTestId("jar-back").click();
	await page.getByTestId("person-row").waitFor({ timeout: 10000 });
	assert.ok(
		page.url().endsWith("#/"),
		`expected #/ after Back, got ${page.url()}`,
	);
	assert.equal(
		await page.getByTestId("person-row").getAttribute("aria-label"),
		"Alex, 2 of 20 marbles",
	);

	// PWA shell assets resolve relative to the Pages subpath.
	const manifest = await page.evaluate(async () =>
		(await fetch("./manifest.json")).json(),
	);
	assert.equal(manifest.name, "Marble Jar");
	assert.equal(manifest.start_url, "./");
	assert.equal(manifest.icons[0].src, "./icons/icon-192.png");
	for (const path of [
		"./manifest.json",
		"./icons/icon-192.png",
		"./icons/icon-512.png",
		"./icons/favicon.png",
	]) {
		const response = await page.request.get(
			new URL(path, `http://127.0.0.1:${port}${base}`).href,
		);
		assert.equal(
			response.status(),
			200,
			`${path} should resolve under /marble-jar/`,
		);
	}
	const wasmType = await page.evaluate(
		() =>
			performance
				.getEntriesByType("resource")
				.find((e) => e.name.endsWith(".wasm"))?.name,
	);
	assert.ok(wasmType, "wasm module loaded");

	assert.deepEqual(errors, [], `browser errors: ${errors.join("; ")}`);
	console.log(
		"web smoke passed: add person, quick log, persistence, room, deep link, back, PWA assets",
	);
	await context.close();
} catch (error) {
	failed = true;
	console.error(error);
	process.exitCode = 1;
} finally {
	await browser.close();
	server.close();
}
if (failed) process.exit(1);
