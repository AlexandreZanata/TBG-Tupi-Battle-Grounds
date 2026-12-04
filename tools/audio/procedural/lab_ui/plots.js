const ink = "#b4c0b2";
const grid = "#3a493c";
const accent = "#e7be79";
const times = [0, .25, .5, .75, 1];
const powers = [-90, -60, -30, 0];
const knownFrequencies = [50, 100, 200, 500, 1000, 2000, 5000, 10000, 16000];

function panel(id, right = 14) {
  const canvas = document.getElementById(id);
  const ctx = canvas.getContext("2d");
  const area = { x: 47, y: 12, w: canvas.width - 47 - right, h: canvas.height - 37 };
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  ctx.font = "11px system-ui, sans-serif";
  ctx.lineWidth = 1;
  return { ctx, ...area };
}

function ticks(area, vertical, entries, lines = true) {
  const { ctx, x, y, w, h } = area;
  ctx.fillStyle = ink;
  ctx.strokeStyle = grid;
  ctx.textBaseline = vertical ? "middle" : "top";
  ctx.textAlign = vertical ? "right" : "center";
  for (const [position, label] of entries) {
    const at = vertical ? y + h * (1 - position) : x + w * position;
    if (lines) {
      ctx.beginPath();
      ctx.moveTo(vertical ? x : at, vertical ? at : y);
      ctx.lineTo(vertical ? x + w : at, vertical ? at : y + h);
      ctx.stroke();
    }
    ctx.fillText(label, vertical ? x - 6 : at, vertical ? at : y + h + 6);
  }
}

function frame({ ctx, x, y, w, h }) {
  ctx.strokeStyle = grid;
  ctx.strokeRect(x, y, w, h);
}

function timeTicks(duration) {
  return times.map((point) => [point, `${(point * duration).toFixed(2)} s`]);
}

function frequencyTicks([low, high], majors) {
  return majors.filter((hz) => hz >= low && hz <= high)
    .map((hz) => [Math.log(hz / low) / Math.log(high / low), hz >= 1000 ? `${hz / 1000}k` : String(hz)]);
}

function drawWaveform(data) {
  const area = panel("waveform", 24);
  const { ctx, x, y, w, h } = area;
  ticks(area, true, [[0, "−1"], [.5, "0"], [1, "+1"]]);
  ticks(area, false, timeTicks(data.duration));
  ctx.strokeStyle = accent;
  ctx.beginPath();
  data.waveform.forEach(([low, high], index) => {
    const time = x + index * w / data.waveform.length;
    ctx.moveTo(time, y + (.5 - .5 * Math.max(-1, low)) * h);
    ctx.lineTo(time, y + (.5 - .5 * Math.min(1, high)) * h);
  });
  ctx.stroke();
  frame(area);
}

function drawSpectrum(data) {
  const area = panel("spectrum");
  const { ctx, x, y, w, h } = area;
  ticks(area, true, powers.map((value) => [(value - data.floor) / -data.floor, String(value)]));
  ticks(area, false, frequencyTicks(data.frequency_range, knownFrequencies));
  ctx.strokeStyle = accent;
  ctx.lineWidth = 1.6;
  ctx.beginPath();
  data.spectrum.forEach((level, index) => {
    const px = x + w * index / (data.spectrum.length - 1);
    const py = y + h * level / data.floor;
    if (index === 0) ctx.moveTo(px, py);
    else ctx.lineTo(px, py);
  });
  ctx.stroke();
  ctx.lineWidth = 1;
  frame(area);
}

function heat(unit) {
  const intensity = unit ** 2;
  return `rgb(${Math.round(17 + intensity * 232)},${Math.round(27 + intensity * 165)},${Math.round(23 + intensity * 85)})`;
}

function drawSpectrogram(data) {
  const area = panel("spectrogram", 45);
  const { ctx, x, y, w, h } = area;
  const raster = data.spectrogram;
  const rows = raster.length;
  const cols = raster[0].length;
  raster.forEach((row, index) => {
    row.forEach((value, column) => {
      ctx.fillStyle = heat((value - data.floor) / -data.floor);
      const left = x + Math.floor(column * w / cols);
      const top = y + Math.floor((rows - index - 1) * h / rows);
      const next = x + Math.ceil((column + 1) * w / cols);
      const bottom = y + Math.ceil((rows - index) * h / rows);
      ctx.fillRect(left, top, next - left, bottom - top);
    });
  });
  ticks(area, true, frequencyTicks(data.frequency_range, [50, 200, 1000, 5000, 16000]), false);
  ticks(area, false, timeTicks(data.duration), false);
  for (let row = 0; row < h; row += 1) {
    ctx.fillStyle = heat(1 - row / h);
    ctx.fillRect(x + w + 8, y + row, 7, 1);
  }
  ctx.fillStyle = ink;
  ctx.textAlign = "left";
  ctx.textBaseline = "middle";
  ctx.fillText("0", x + w + 19, y + 3);
  ctx.fillText(String(data.floor), x + w + 19, y + h - 3);
  frame(area);
}

export function drawPlots(data) {
  drawWaveform(data);
  drawSpectrum(data);
  drawSpectrogram(data);
}

export function clearPlots() {
  for (const id of ["waveform", "spectrum", "spectrogram"]) panel(id);
}
