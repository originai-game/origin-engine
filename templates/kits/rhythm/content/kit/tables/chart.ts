import { file } from "@origingame/engine/author";

// 120 BPM (1 beat = 30 fixed ticks at 60 Hz). kind: 0 = tap, 1 = accent.
export default file.table({
  record: "ChartNoteRow",
  rows: [
    { id: "n-00", values: { tick: 90, lane: 0, kind: 0, beat: 3.0 } },
    { id: "n-01", values: { tick: 120, lane: 1, kind: 0, beat: 4.0 } },
    { id: "n-02", values: { tick: 150, lane: 2, kind: 0, beat: 5.0 } },
    { id: "n-03", values: { tick: 180, lane: 3, kind: 1, beat: 6.0 } },
    { id: "n-04", values: { tick: 210, lane: 2, kind: 0, beat: 7.0 } },
    { id: "n-05", values: { tick: 225, lane: 1, kind: 0, beat: 7.5 } },
    { id: "n-06", values: { tick: 240, lane: 0, kind: 1, beat: 8.0 } },
    { id: "n-07", values: { tick: 270, lane: 1, kind: 0, beat: 9.0 } },
    { id: "n-08", values: { tick: 285, lane: 2, kind: 0, beat: 9.5 } },
    { id: "n-09", values: { tick: 300, lane: 3, kind: 1, beat: 10.0 } },
    { id: "n-10", values: { tick: 330, lane: 0, kind: 0, beat: 11.0 } },
    { id: "n-11", values: { tick: 345, lane: 2, kind: 0, beat: 11.5 } },
    { id: "n-12", values: { tick: 360, lane: 1, kind: 0, beat: 12.0 } },
    { id: "n-13", values: { tick: 375, lane: 3, kind: 1, beat: 12.5 } },
    { id: "n-14", values: { tick: 390, lane: 2, kind: 0, beat: 13.0 } },
    { id: "n-15", values: { tick: 405, lane: 0, kind: 0, beat: 13.5 } },
    { id: "n-16", values: { tick: 420, lane: 3, kind: 1, beat: 14.0 } },
    { id: "n-17", values: { tick: 435, lane: 1, kind: 0, beat: 14.5 } },
    { id: "n-18", values: { tick: 450, lane: 0, kind: 0, beat: 15.0 } },
    { id: "n-19", values: { tick: 465, lane: 1, kind: 0, beat: 15.5 } },
    { id: "n-20", values: { tick: 480, lane: 2, kind: 0, beat: 16.0 } },
    { id: "n-21", values: { tick: 495, lane: 3, kind: 1, beat: 16.5 } },
    { id: "n-22", values: { tick: 525, lane: 1, kind: 0, beat: 17.5 } },
    { id: "n-23", values: { tick: 555, lane: 2, kind: 1, beat: 18.5 } },
  ],
});
