import { BROWSER_TIMEZONE } from "../../utils/time";

const COMMON = [
  "Asia/Kolkata",
  "Asia/Dubai",
  "Asia/Singapore",
  "Asia/Jakarta",
  "Europe/London",
  "Europe/Berlin",
  "America/New_York",
  "America/Sao_Paulo",
  "Africa/Lagos",
  "Australia/Sydney",
  "UTC",
];

export const TIMEZONES = [...new Set([BROWSER_TIMEZONE, ...COMMON])];
