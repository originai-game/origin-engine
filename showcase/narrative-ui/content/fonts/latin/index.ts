import { file, ref } from "@origingame/engine/author";

export default file["font-extension"]({
  kind: "font",
  name: "latin",
  languages: ["en"],
  scripts: ["Latn"],
  faces: [ref("base/fonts/latin/NotoSans-Latin")],
  hyphenation: ["assets/fonts/latin/en.hyph"],
});
