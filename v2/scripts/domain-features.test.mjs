import test from "node:test";
import assert from "node:assert/strict";
import {
  ALL_TIMEZONES,
  FIXED_UTC_OFFSETS,
  IANA_TIMEZONES,
  formatTimeInZone,
  searchTimezones,
  toProcessTzEnvValue,
} from "../apps/desktop/src/features/timezone/catalog.ts";
import {
  buildEffectiveEnvPreview,
  createDefaultLaunchProfile,
  fromBackendProfile,
  toBackendProfile,
  validateLaunchProfile,
} from "../apps/desktop/src/features/timezone/profiles.ts";
import {
  filterFonts,
  isCompareReady,
  summarizeFontShelf,
  toggleCompareSelection,
} from "../apps/desktop/src/features/fonts/model.ts";

test("时区清单覆盖 120+ IANA 地区（含亚利桑那/阿拉斯加/阿留申/夏威夷）与 27 项固定偏移", () => {
  assert.ok(
    IANA_TIMEZONES.length >= 120,
    `期望至少 120 个 IANA 时区，实际为 ${IANA_TIMEZONES.length}`
  );
  assert.equal(FIXED_UTC_OFFSETS.length, 27);
  assert.equal(ALL_TIMEZONES.length, IANA_TIMEZONES.length + 27);

  const ids = new Set(IANA_TIMEZONES.map((z) => z.id));
  for (const required of [
    "America/Phoenix",
    "America/Anchorage",
    "America/Adak",
    "Pacific/Honolulu",
    "America/Los_Angeles",
    "Asia/Shanghai",
    "Asia/Tokyo",
    "Europe/London",
  ]) {
    assert.ok(ids.has(required), `缺少必要 IANA 时区: ${required}`);
  }

  // 所有 IANA 时区均能通过 Intl.DateTimeFormat 实测格式化
  const fixedDate = new Date("2026-07-01T12:00:00Z");
  for (const tz of IANA_TIMEZONES) {
    const formatted = formatTimeInZone(fixedDate, tz.id);
    assert.match(formatted.offsetLabel, /^UTC[+-]\d{2}:\d{2}$/);
  }
});

test("时区搜索与固定偏移 POSIX TZ 符号转换正确", () => {
  const az = searchTimezones("亚利桑那");
  assert.ok(az.some((z) => z.id === "America/Phoenix"));

  const jp = searchTimezones("tokyo", "亚洲");
  assert.ok(jp.some((z) => z.id === "Asia/Tokyo"));

  assert.equal(toProcessTzEnvValue("America/Los_Angeles"), "America/Los_Angeles");
  assert.equal(toProcessTzEnvValue("UTC+08:00"), "UTC-8");
  assert.equal(toProcessTzEnvValue("UTC-05:00"), "UTC+5");
  assert.equal(toProcessTzEnvValue("UTC"), "UTC0");
});

test("启动档案校验能拦截高危注入环境变量与非法代理，并正确生成环境变量预览", () => {
  const profile = createDefaultLaunchProfile("p1");
  profile.appPath = "/Applications/Codex.app";
  profile.proxyUrl = "socks5://127.0.0.1:1080";
  profile.linkedTool = "cc-switch";
  profile.linkedProfileRef = "us-work";
  profile.extraEnv = { MY_FLAG: "1" };

  const ok = validateLaunchProfile(profile);
  assert.equal(ok.valid, true);
  const env = buildEffectiveEnvPreview(profile);
  assert.equal(env.TZ, "America/Los_Angeles");
  assert.equal(env.HTTPS_PROXY, "socks5://127.0.0.1:1080");
  assert.equal(env.MY_FLAG, "1");

  const dangerous = {
    ...profile,
    proxyUrl: "ftp://bad-proxy",
    extraEnv: { DYLD_INSERT_LIBRARIES: "/tmp/evil.dylib", "bad-key": "1" },
  };
  const bad = validateLaunchProfile(dangerous);
  assert.equal(bad.valid, false);
  assert.ok(bad.errors.some((e) => e.includes("DYLD_INSERT_LIBRARIES")));
  assert.ok(bad.errors.some((e) => e.includes("代理地址")));
  assert.ok(bad.errors.some((e) => e.includes("环境变量名非法")));

  const relHook = { ...profile, preLaunchHook: "relative/hook.sh" };
  const badHook = validateLaunchProfile(relHook);
  assert.equal(badHook.valid, false);
  assert.ok(badHook.errors.some((e) => e.includes("绝对路径")));

  const absHookProfile = {
    ...profile,
    args: ["--flag"],
    preLaunchHook: "/usr/local/bin/my-hook.sh",
    hookArgs: ["--sync"],
    hookTimeoutSecs: 20,
  };
  const backendDto = toBackendProfile(absHookProfile);
  assert.equal(backendDto.target, "/Applications/Codex.app");
  assert.equal(backendDto.hook?.executable, "/usr/local/bin/my-hook.sh");
  assert.deepEqual(backendDto.hook?.args, ["--sync"]);
  const roundtrip = fromBackendProfile(backendDto);
  assert.equal(roundtrip.appPath, "/Applications/Codex.app");
  assert.equal(roundtrip.preLaunchHook, "/usr/local/bin/my-hook.sh");
  assert.deepEqual(roundtrip.hookArgs, ["--sync"]);
});

test("本地字体架筛选、分组统计与 2-4 栏对比边界", () => {
  const sampleFonts = [
    {
      id: "f1",
      family: "思源黑体",
      style: "Bold",
      weight: 700,
      source: "system",
      activated: true,
      groups: ["poster", "sans"],
      licenseTag: "free_commercial",
      languageCoverage: ["zh", "en"],
    },
    {
      id: "f2",
      family: "得意黑",
      style: "Regular",
      weight: 400,
      source: "local_folder",
      filePath: "/Fonts/SmileySans.otf",
      activated: false,
      groups: ["poster"],
      licenseTag: "free_commercial",
      languageCoverage: ["zh", "en"],
    },
    {
      id: "f3",
      family: "Helvetica Neue",
      style: "Medium",
      weight: 500,
      source: "system",
      activated: true,
      groups: ["sans"],
      licenseTag: "commercial_owned",
      languageCoverage: ["en"],
    },
    {
      id: "f4",
      family: "测试手写体",
      style: "Regular",
      weight: 400,
      source: "local_folder",
      activated: false,
      groups: ["hand"],
      licenseTag: "personal_only",
      languageCoverage: ["zh"],
    },
    {
      id: "f5",
      family: "第五款字体",
      style: "Regular",
      weight: 400,
      source: "system",
      activated: true,
      groups: ["sans"],
      licenseTag: "unknown",
      languageCoverage: ["zh"],
    },
  ];

  const filtered = filterFonts(sampleFonts, {
    query: "",
    groupId: "poster",
    licenseTag: "free_commercial",
    source: "local_folder",
    onlyActivated: false,
  });
  assert.equal(filtered.length, 1);
  assert.equal(filtered[0].id, "f2");

  const stats = summarizeFontShelf(sampleFonts);
  assert.equal(stats.total, 5);
  assert.equal(stats.localUnactivated, 2);
  assert.equal(stats.freeCommercial, 2);
  assert.equal(stats.byGroup.poster, 2);

  let selected = [];
  selected = toggleCompareSelection(selected, "f1").next;
  assert.equal(isCompareReady(selected), false);
  selected = toggleCompareSelection(selected, "f2").next;
  assert.equal(isCompareReady(selected), true);
  selected = toggleCompareSelection(selected, "f3").next;
  selected = toggleCompareSelection(selected, "f4").next;
  const fifth = toggleCompareSelection(selected, "f5");
  assert.equal(fifth.limitReached, true);
  assert.equal(fifth.next.length, 4);
});
