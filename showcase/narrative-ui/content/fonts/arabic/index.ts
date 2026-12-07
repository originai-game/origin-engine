import { file, ref } from "@origingame/engine/author";

export default file["font-extension"]({
  kind: "font",
  name: "arabic",
  languages: ["ar"],
  scripts: ["Arab"],
  faces: [ref("base/fonts/arabic/NotoSansArabic-subset")],
  hyphenation: [],
});
