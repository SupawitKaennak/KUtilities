import { translations as locale0 } from "./locales/common";
import { translations as locale1 } from "./locales/ai";
import { translations as locale2 } from "./locales/automation";
import { translations as locale3 } from "./locales/clipboard";
import { translations as locale4 } from "./locales/converter";
import { translations as locale5 } from "./locales/file-tools";
import { translations as locale6 } from "./locales/launcher";
import { translations as locale7 } from "./locales/network";
import { translations as locale8 } from "./locales/ocr";
import { translations as locale9 } from "./locales/screen-capture";
import { translations as locale10 } from "./locales/storage";
import { translations as locale11 } from "./locales/system-monitor";
import { translations as locale12 } from "./locales/window-manager";
import { translations as memoryCleanup } from "./locales/memory-cleanup";

// Keep shared and feature vocabulary in separate files; keys remain available globally.
export const english: Record<string, string> = {
  ...locale0,
  ...locale1,
  ...locale2,
  ...locale3,
  ...locale4,
  ...locale5,
  ...locale6,
  ...locale7,
  ...locale8,
  ...locale9,
  ...locale10,
  ...locale11,
  ...locale12,
  ...memoryCleanup,
};
