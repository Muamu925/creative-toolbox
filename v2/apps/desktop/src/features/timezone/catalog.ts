export type TimezoneRegion =
  | "美国与北美"
  | "亚洲"
  | "欧洲"
  | "大洋洲"
  | "拉丁美洲"
  | "中东与非洲"
  | "固定偏移";

export interface TimezoneEntry {
  id: string;
  kind: "iana" | "fixed_offset";
  iana?: string;
  offsetMinutes?: number;
  labelZh: string;
  labelEn: string;
  country: string;
  region: TimezoneRegion;
  keywords: string[];
}

export interface FormattedZoneTime {
  id: string;
  displayTime: string;
  displayDate: string;
  weekday: string;
  offsetLabel: string;
  diffFromLocalHours: number;
}

const RAW_IANA_ZONES: [string, string, string, string, TimezoneRegion, string[]][] = [
  // 美国与北美（含亚利桑那、阿拉斯加、阿留申、夏威夷等特殊区）
  ["America/Los_Angeles", "洛杉矶 / 硅谷", "Los Angeles", "美国", "美国与北美", ["pst", "pdt", "pacific", "sf", "san francisco", "seattle", "美西"]],
  ["America/New_York", "纽约 / 华盛顿", "New York", "美国", "美国与北美", ["est", "edt", "eastern", "boston", "miami", "美东"]],
  ["America/Chicago", "芝加哥 / 达拉斯", "Chicago", "美国", "美国与北美", ["cst", "cdt", "central", "houston", "austin", "美中"]],
  ["America/Denver", "丹佛 / 盐湖城", "Denver", "美国", "美国与北美", ["mst", "mdt", "mountain", "山地"]],
  ["America/Phoenix", "菲尼克斯（亚利桑那·无夏令时）", "Phoenix (Arizona)", "美国", "美国与北美", ["arizona", "no dst", "亚利桑那"]],
  ["America/Anchorage", "安克雷奇（阿拉斯加）", "Anchorage (Alaska)", "美国", "美国与北美", ["alaska", "akst", "阿拉斯加"]],
  ["America/Juneau", "朱诺（阿拉斯加东南）", "Juneau", "美国", "美国与北美", ["alaska", "阿拉斯加"]],
  ["America/Nome", "诺姆（阿拉斯加西部）", "Nome", "美国", "美国与北美", ["alaska", "阿拉斯加"]],
  ["America/Adak", "阿达克（阿留申群岛）", "Adak (Aleutian)", "美国", "美国与北美", ["aleutian", "hst", "阿留申"]],
  ["Pacific/Honolulu", "火奴鲁鲁（夏威夷·无夏令时）", "Honolulu (Hawaii)", "美国", "美国与北美", ["hawaii", "hst", "夏威夷"]],
  ["America/Detroit", "底特律", "Detroit", "美国", "美国与北美", ["michigan", "美东"]],
  ["America/Indiana/Indianapolis", "印第安纳波利斯", "Indianapolis", "美国", "美国与北美", ["indiana"]],
  ["America/Kentucky/Louisville", "路易斯维尔", "Louisville", "美国", "美国与北美", ["kentucky"]],
  ["America/Boise", "博伊西", "Boise", "美国", "美国与北美", ["idaho"]],
  ["America/Puerto_Rico", "圣胡安（波多黎各）", "Puerto Rico", "美国", "美国与北美", ["ast", "波多黎各"]],
  ["America/Toronto", "多伦多", "Toronto", "加拿大", "美国与北美", ["canada", "est", "多伦多"]],
  ["America/Vancouver", "温哥华", "Vancouver", "加拿大", "美国与北美", ["canada", "pst", "温哥华"]],
  ["America/Montreal", "蒙特利尔", "Montreal", "加拿大", "美国与北美", ["canada", "quebec"]],
  ["America/Edmonton", "埃德蒙顿 / 卡尔加里", "Edmonton", "加拿大", "美国与北美", ["canada", "calgary", "alberta"]],
  ["America/Winnipeg", "温尼伯", "Winnipeg", "加拿大", "美国与北美", ["canada", "manitoba"]],
  ["America/Halifax", "哈利法克斯", "Halifax", "加拿大", "美国与北美", ["canada", "atlantic"]],
  ["America/St_Johns", "圣约翰斯（纽芬兰）", "St. John's", "加拿大", "美国与北美", ["newfoundland", "canada"]],
  ["America/Regina", "里贾纳（萨斯喀彻温·无夏令时）", "Regina", "加拿大", "美国与北美", ["saskatchewan", "canada"]],
  ["America/Whitehorse", "怀特霍斯（育空）", "Whitehorse", "加拿大", "美国与北美", ["yukon", "canada"]],

  // 亚洲
  ["Asia/Shanghai", "上海 / 北京", "Shanghai / Beijing", "中国", "亚洲", ["beijing", "china", "cst", "北京", "中国"]],
  ["Asia/Hong_Kong", "香港", "Hong Kong", "中国香港", "亚洲", ["hk", "hkt", "香港"]],
  ["Asia/Taipei", "台北", "Taipei", "中国台湾", "亚洲", ["tw", "taiwan", "台北"]],
  ["Asia/Macau", "澳门", "Macau", "中国澳门", "亚洲", ["mo", "macao", "澳门"]],
  ["Asia/Tokyo", "东京 / 大阪", "Tokyo", "日本", "亚洲", ["japan", "jst", "osaka", "日本", "东京"]],
  ["Asia/Seoul", "首尔", "Seoul", "韩国", "亚洲", ["korea", "kst", "韩国", "首尔"]],
  ["Asia/Singapore", "新加坡", "Singapore", "新加坡", "亚洲", ["sg", "sgt", "新加坡"]],
  ["Asia/Kuala_Lumpur", "吉隆坡", "Kuala Lumpur", "马来西亚", "亚洲", ["malaysia", "my", "马来西亚"]],
  ["Asia/Bangkok", "曼谷", "Bangkok", "泰国", "亚洲", ["thailand", "th", "泰国"]],
  ["Asia/Ho_Chi_Minh", "胡志明市 / 河内", "Ho Chi Minh City", "越南", "亚洲", ["vietnam", "vn", "越南"]],
  ["Asia/Jakarta", "雅加达", "Jakarta", "印度尼西亚", "亚洲", ["indonesia", "id", "wib"]],
  ["Asia/Makassar", "望加锡 / 巴厘岛", "Makassar / Bali", "印度尼西亚", "亚洲", ["bali", "wita"]],
  ["Asia/Manila", "马尼拉", "Manila", "菲律宾", "亚洲", ["philippines", "ph"]],
  ["Asia/Phnom_Penh", "金边", "Phnom Penh", "柬埔寨", "亚洲", ["cambodia"]],
  ["Asia/Yangon", "仰光", "Yangon", "缅甸", "亚洲", ["myanmar", "rangoon"]],
  ["Asia/Kolkata", "新德里 / 孟买 / 班加罗尔", "Kolkata / Mumbai", "印度", "亚洲", ["india", "ist", "delhi", "bangalore", "印度"]],
  ["Asia/Kathmandu", "加德满都", "Kathmandu", "尼泊尔", "亚洲", ["nepal"]],
  ["Asia/Dhaka", "达卡", "Dhaka", "孟加拉国", "亚洲", ["bangladesh"]],
  ["Asia/Colombo", "科伦坡", "Colombo", "斯里兰卡", "亚洲", ["sri lanka"]],
  ["Asia/Karachi", "卡拉奇", "Karachi", "巴基斯坦", "亚洲", ["pakistan", "pkt"]],
  ["Asia/Almaty", "阿拉木图", "Almaty", "哈萨克斯坦", "亚洲", ["kazakhstan"]],
  ["Asia/Tashkent", "塔什干", "Tashkent", "乌兹别克斯坦", "亚洲", ["uzbekistan"]],
  ["Asia/Baku", "巴库", "Baku", "阿塞拜疆", "亚洲", ["azerbaijan"]],
  ["Asia/Tbilisi", "第比利斯", "Tbilisi", "格鲁吉亚", "亚洲", ["georgia"]],
  ["Asia/Yerevan", "埃里温", "Yerevan", "亚美尼亚", "亚洲", ["armenia"]],
  ["Asia/Ulaanbaatar", "乌兰巴托", "Ulaanbaatar", "蒙古", "亚洲", ["mongolia"]],
  ["Asia/Novosibirsk", "新西伯利亚", "Novosibirsk", "俄罗斯", "亚洲", ["russia", "siberia"]],
  ["Asia/Vladivostok", "符拉迪沃斯托克（海参崴）", "Vladivostok", "俄罗斯", "亚洲", ["russia"]],
  ["Asia/Yekaterinburg", "叶卡捷琳堡", "Yekaterinburg", "俄罗斯", "亚洲", ["russia"]],
  ["Asia/Irkutsk", "伊尔库茨克", "Irkutsk", "俄罗斯", "亚洲", ["russia"]],
  ["Asia/Kamchatka", "堪察加", "Kamchatka", "俄罗斯", "亚洲", ["russia"]],
  ["Asia/Urumqi", "乌鲁木齐", "Urumqi", "中国", "亚洲", ["xinjiang"]],
  ["Asia/Brunei", "斯里巴加湾", "Brunei", "文莱", "亚洲", ["brunei"]],
  ["Asia/Vientiane", "万象", "Vientiane", "老挝", "亚洲", ["laos"]],

  // 欧洲
  ["Europe/London", "伦敦", "London", "英国", "欧洲", ["uk", "gmt", "bst", "britain", "英国", "伦敦"]],
  ["Europe/Dublin", "都柏林", "Dublin", "爱尔兰", "欧洲", ["ireland"]],
  ["Europe/Lisbon", "里斯本", "Lisbon", "葡萄牙", "欧洲", ["portugal"]],
  ["Europe/Paris", "巴黎", "Paris", "法国", "欧洲", ["france", "cet", "cest", "法国", "巴黎"]],
  ["Europe/Berlin", "柏林 / 法兰克福", "Berlin / Frankfurt", "德国", "欧洲", ["germany", "frankfurt", "munich", "德国", "法兰克福"]],
  ["Europe/Amsterdam", "阿姆斯特丹", "Amsterdam", "荷兰", "欧洲", ["netherlands", "nl", "荷兰"]],
  ["Europe/Brussels", "布鲁塞尔", "Brussels", "比利时", "欧洲", ["belgium"]],
  ["Europe/Zurich", "苏黎世 / 日内瓦", "Zurich", "瑞士", "欧洲", ["switzerland", "geneva", "瑞士"]],
  ["Europe/Vienna", "维也纳", "Vienna", "奥地利", "欧洲", ["austria"]],
  ["Europe/Madrid", "马德里 / 巴塞罗那", "Madrid", "西班牙", "欧洲", ["spain", "barcelona", "西班牙"]],
  ["Europe/Rome", "罗马 / 米兰", "Rome / Milan", "意大利", "欧洲", ["italy", "milan", "意大利"]],
  ["Europe/Stockholm", "斯德哥尔摩", "Stockholm", "瑞典", "欧洲", ["sweden"]],
  ["Europe/Oslo", "奥斯陆", "Oslo", "挪威", "欧洲", ["norway"]],
  ["Europe/Copenhagen", "哥本哈根", "Copenhagen", "丹麦", "欧洲", ["denmark"]],
  ["Europe/Helsinki", "赫尔辛基", "Helsinki", "芬兰", "欧洲", ["finland", "eet"]],
  ["Europe/Warsaw", "华沙", "Warsaw", "波兰", "欧洲", ["poland"]],
  ["Europe/Prague", "布拉格", "Prague", "捷克", "欧洲", ["czech"]],
  ["Europe/Budapest", "布达佩斯", "Budapest", "匈牙利", "欧洲", ["hungary"]],
  ["Europe/Athens", "雅典", "Athens", "希腊", "欧洲", ["greece"]],
  ["Europe/Bucharest", "布加勒斯特", "Bucharest", "罗马尼亚", "欧洲", ["romania"]],
  ["Europe/Sofia", "索非亚", "Sofia", "保加利亚", "欧洲", ["bulgaria"]],
  ["Europe/Kyiv", "基辅", "Kyiv", "乌克兰", "欧洲", ["ukraine", "kiev"]],
  ["Europe/Moscow", "莫斯科", "Moscow", "俄罗斯", "欧洲", ["russia", "msk"]],
  ["Europe/Istanbul", "伊斯坦布尔", "Istanbul", "土耳其", "欧洲", ["turkey", "tr", "土耳其"]],
  ["Europe/Tallinn", "塔林", "Tallinn", "爱沙尼亚", "欧洲", ["estonia"]],
  ["Europe/Riga", "里加", "Riga", "拉脱维亚", "欧洲", ["latvia"]],
  ["Europe/Vilnius", "维尔纽斯", "Vilnius", "立陶宛", "欧洲", ["lithuania"]],
  ["Europe/Luxembourg", "卢森堡", "Luxembourg", "卢森堡", "欧洲", ["luxembourg"]],
  ["Europe/Belgrade", "贝尔格莱德", "Belgrade", "塞尔维亚", "欧洲", ["serbia"]],
  ["Europe/Zagreb", "萨格勒布", "Zagreb", "克罗地亚", "欧洲", ["croatia"]],
  ["Europe/Bratislava", "布拉迪斯拉发", "Bratislava", "斯洛伐克", "欧洲", ["slovakia"]],
  ["Europe/Ljubljana", "卢布尔雅那", "Ljubljana", "斯洛文尼亚", "欧洲", ["slovenia"]],
  ["Atlantic/Reykjavik", "雷克雅未克", "Reykjavik", "冰岛", "欧洲", ["iceland", "gmt"]],

  // 大洋洲
  ["Australia/Sydney", "悉尼 / 堪培拉", "Sydney", "澳大利亚", "大洋洲", ["australia", "aest", "aedt", "澳洲", "悉尼"]],
  ["Australia/Melbourne", "墨尔本", "Melbourne", "澳大利亚", "大洋洲", ["australia", "墨尔本"]],
  ["Australia/Brisbane", "布里斯班（无夏令时）", "Brisbane", "澳大利亚", "大洋洲", ["australia", "queensland"]],
  ["Australia/Perth", "珀斯", "Perth", "澳大利亚", "大洋洲", ["australia", "awst"]],
  ["Australia/Adelaide", "阿德莱德", "Adelaide", "澳大利亚", "大洋洲", ["australia", "acst"]],
  ["Australia/Darwin", "达尔文", "Darwin", "澳大利亚", "大洋洲", ["australia"]],
  ["Australia/Hobart", "霍巴特", "Hobart", "澳大利亚", "大洋洲", ["tasmania"]],
  ["Pacific/Auckland", "奥克兰 / 惠灵顿", "Auckland", "新西兰", "大洋洲", ["new zealand", "nzst", "新西兰"]],
  ["Pacific/Fiji", "苏瓦（斐济）", "Fiji", "斐济", "大洋洲", ["fiji"]],
  ["Pacific/Guam", "关岛", "Guam", "关岛", "大洋洲", ["guam"]],

  // 拉丁美洲
  ["America/Mexico_City", "墨西哥城", "Mexico City", "墨西哥", "拉丁美洲", ["mexico", "mx"]],
  ["America/Cancun", "坎昆", "Cancun", "墨西哥", "拉丁美洲", ["mexico"]],
  ["America/Tijuana", "蒂华纳", "Tijuana", "墨西哥", "拉丁美洲", ["mexico"]],
  ["America/Bogota", "波哥大", "Bogota", "哥伦比亚", "拉丁美洲", ["colombia"]],
  ["America/Lima", "利马", "Lima", "秘鲁", "拉丁美洲", ["peru"]],
  ["America/Santiago", "圣地亚哥", "Santiago", "智利", "拉丁美洲", ["chile"]],
  ["America/Sao_Paulo", "圣保罗 / 里约热内卢", "Sao Paulo", "巴西", "拉丁美洲", ["brazil", "brt", "巴西"]],
  ["America/Argentina/Buenos_Aires", "布宜诺斯艾利斯", "Buenos Aires", "阿根廷", "拉丁美洲", ["argentina"]],
  ["America/Montevideo", "蒙得维的亚", "Montevideo", "乌拉圭", "拉丁美洲", ["uruguay"]],
  ["America/Panama", "巴拿马城", "Panama", "巴拿马", "拉丁美洲", ["panama"]],
  ["America/Costa_Rica", "圣何塞（哥斯达黎加）", "Costa Rica", "哥斯达黎加", "拉丁美洲", ["costa rica"]],
  ["America/Caracas", "加拉加斯", "Caracas", "委内瑞拉", "拉丁美洲", ["venezuela"]],

  // 中东与非洲
  ["Asia/Dubai", "迪拜 / 阿布扎比", "Dubai", "阿联酋", "中东与非洲", ["uae", "gst", "迪拜"]],
  ["Asia/Riyadh", "利雅得", "Riyadh", "沙特阿拉伯", "中东与非洲", ["saudi"]],
  ["Asia/Qatar", "多哈", "Doha", "卡塔尔", "中东与非洲", ["qatar"]],
  ["Asia/Kuwait", "科威特城", "Kuwait", "科威特", "中东与非洲", ["kuwait"]],
  ["Asia/Jerusalem", "耶路撒冷 / 特拉维夫", "Jerusalem / Tel Aviv", "以色列", "中东与非洲", ["israel"]],
  ["Asia/Tehran", "德黑兰", "Tehran", "伊朗", "中东与非洲", ["iran"]],
  ["Africa/Cairo", "开罗", "Cairo", "埃及", "中东与非洲", ["egypt"]],
  ["Africa/Johannesburg", "约翰内斯堡 / 开普敦", "Johannesburg", "南非", "中东与非洲", ["south africa", "sast"]],
  ["Africa/Lagos", "拉各斯", "Lagos", "尼日利亚", "中东与非洲", ["nigeria", "wat"]],
  ["Africa/Nairobi", "内罗毕", "Nairobi", "肯尼亚", "中东与非洲", ["kenya", "eat"]],
  ["Africa/Casablanca", "卡萨布兰卡", "Casablanca", "摩洛哥", "中东与非洲", ["morocco"]],
  ["Africa/Accra", "阿克拉", "Accra", "加纳", "中东与非洲", ["ghana"]],
  ["Africa/Algiers", "阿尔及尔", "Algiers", "阿尔及利亚", "中东与非洲", ["algeria"]],
];

export const IANA_TIMEZONES: TimezoneEntry[] = RAW_IANA_ZONES.map(
  ([iana, labelZh, labelEn, country, region, keywords]) => ({
    id: iana,
    kind: "iana",
    iana,
    labelZh,
    labelEn,
    country,
    region,
    keywords,
  })
);

export const FIXED_UTC_OFFSETS: TimezoneEntry[] = Array.from({ length: 27 }, (_, idx) => {
  const hour = idx - 12; // -12 .. +14
  const sign = hour >= 0 ? "+" : "-";
  const absStr = String(Math.abs(hour)).padStart(2, "0");
  const id = hour === 0 ? "UTC" : `UTC${sign}${absStr}:00`;
  const shortLabel = hour === 0 ? "UTC+0" : `UTC${sign}${Math.abs(hour)}`;
  return {
    id,
    kind: "fixed_offset",
    offsetMinutes: hour * 60,
    labelZh: `固定偏移 ${shortLabel}`,
    labelEn: `Fixed Offset ${id}`,
    country: "固定偏移",
    region: "固定偏移",
    keywords: [shortLabel.toLowerCase(), id.toLowerCase(), `gmt${sign}${Math.abs(hour)}`],
  };
});

export const ALL_TIMEZONES: TimezoneEntry[] = [...IANA_TIMEZONES, ...FIXED_UTC_OFFSETS];

export function findTimezoneById(id: string): TimezoneEntry | undefined {
  return ALL_TIMEZONES.find((tz) => tz.id === id);
}

export function isSupportedTimezoneId(id: string): boolean {
  if (findTimezoneById(id)) return true;
  try {
    new Intl.DateTimeFormat("en-US", { timeZone: id });
    return true;
  } catch {
    return false;
  }
}

export function searchTimezones(
  query: string,
  region?: TimezoneRegion | "全部"
): TimezoneEntry[] {
  const q = query.trim().toLowerCase();
  return ALL_TIMEZONES.filter((tz) => {
    if (region && region !== "全部" && tz.region !== region) {
      return false;
    }
    if (!q) return true;
    return (
      tz.id.toLowerCase().includes(q) ||
      tz.labelZh.toLowerCase().includes(q) ||
      tz.labelEn.toLowerCase().includes(q) ||
      tz.country.toLowerCase().includes(q) ||
      tz.region.toLowerCase().includes(q) ||
      tz.keywords.some((k) => k.toLowerCase().includes(q))
    );
  });
}

function getZoneOffsetMinutes(date: Date, iana: string): number {
  const parts = new Intl.DateTimeFormat("en-US", {
    timeZone: iana,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hourCycle: "h23",
  }).formatToParts(date);

  const map: Record<string, number> = {};
  for (const part of parts) {
    if (part.type !== "literal") {
      map[part.type] = Number(part.value);
    }
  }
  const asUtc = Date.UTC(
    map.year,
    (map.month ?? 1) - 1,
    map.day ?? 1,
    map.hour ?? 0,
    map.minute ?? 0,
    map.second ?? 0
  );
  return Math.round((asUtc - date.getTime()) / 60000);
}

function formatOffsetLabel(offsetMinutes: number): string {
  const sign = offsetMinutes >= 0 ? "+" : "-";
  const abs = Math.abs(offsetMinutes);
  const hh = String(Math.floor(abs / 60)).padStart(2, "0");
  const mm = String(abs % 60).padStart(2, "0");
  return `UTC${sign}${hh}:${mm}`;
}

export function formatTimeInZone(date: Date, tzId: string): FormattedZoneTime {
  const localOffsetMinutes = -date.getTimezoneOffset();
  const entry = findTimezoneById(tzId);

  if (entry && entry.kind === "fixed_offset" && entry.offsetMinutes !== undefined) {
    const shifted = new Date(date.getTime() + entry.offsetMinutes * 60000);
    const displayDate = new Intl.DateTimeFormat("zh-CN", {
      timeZone: "UTC",
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
    }).format(shifted);
    const displayTime = new Intl.DateTimeFormat("zh-CN", {
      timeZone: "UTC",
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
      hourCycle: "h23",
    }).format(shifted);
    const weekday = new Intl.DateTimeFormat("zh-CN", {
      timeZone: "UTC",
      weekday: "short",
    }).format(shifted);

    return {
      id: tzId,
      displayDate,
      displayTime,
      weekday,
      offsetLabel: formatOffsetLabel(entry.offsetMinutes),
      diffFromLocalHours: Number(((entry.offsetMinutes - localOffsetMinutes) / 60).toFixed(2)),
    };
  }

  const iana = entry?.iana ?? tzId;
  const zoneOffsetMinutes = getZoneOffsetMinutes(date, iana);

  const displayDate = new Intl.DateTimeFormat("zh-CN", {
    timeZone: iana,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
  }).format(date);
  const displayTime = new Intl.DateTimeFormat("zh-CN", {
    timeZone: iana,
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hourCycle: "h23",
  }).format(date);
  const weekday = new Intl.DateTimeFormat("zh-CN", {
    timeZone: iana,
    weekday: "short",
  }).format(date);

  return {
    id: tzId,
    displayDate,
    displayTime,
    weekday,
    offsetLabel: formatOffsetLabel(zoneOffsetMinutes),
    diffFromLocalHours: Number(((zoneOffsetMinutes - localOffsetMinutes) / 60).toFixed(2)),
  };
}

/**
 * 转换为 POSIX / Rust 进程级 TZ 环境变量值：
 * - IANA 直接传入（如 America/Los_Angeles）
 * - 固定偏移转换为 POSIX TZ（注意 POSIX 符号与 UTC 相反：UTC+8 => UTC-8）
 */
export function toProcessTzEnvValue(tzId: string): string {
  const entry = findTimezoneById(tzId);
  if (entry?.kind === "fixed_offset" && entry.offsetMinutes !== undefined) {
    if (entry.offsetMinutes === 0) return "UTC0";
    const hours = Math.trunc(entry.offsetMinutes / 60);
    const posixSign = hours > 0 ? "-" : "+";
    return `UTC${posixSign}${Math.abs(hours)}`;
  }
  return entry?.iana ?? tzId;
}
