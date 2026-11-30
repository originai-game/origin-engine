import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "Browser host fixture",
  "id": "browser-host",
  "entry": "src/main.ts",
  "create": {
    "form": "2d"
  }
});
