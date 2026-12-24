import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "UI text fixture",
  "id": "ui-text",
  "entry": "src/main.ts",
  "create": {
    "form": "2d",
    "lang": ["en", "zh-CN", "ar"]
  }
});
