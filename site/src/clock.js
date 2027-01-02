// The picture at the top of the page: on a clock with n hours, every hour points to k times itself.
const canvas = document.querySelector("#clock"), pen = canvas.getContext("2d");
const hours = document.querySelector("#hours"), factor = document.querySelector("#factor"), says = document.querySelector("#says");
const still = matchMedia("(prefers-reduced-motion: reduce)");
const divisor = (a, b) => (b ? divisor(b, a % b) : a);
let taken = still.matches, seen = true, size = 0, last;

const fit = () => {
  size = Math.round(Math.min(canvas.clientWidth, canvas.clientHeight) * Math.min(devicePixelRatio, 2));
  canvas.width = canvas.height = size;
};
const draw = (n, k) => {
  const middle = size / 2, radius = size * 0.46;
  const at = (i) => { const turn = (i / n) * 2 * Math.PI - Math.PI / 2; return [middle + radius * Math.cos(turn), middle + radius * Math.sin(turn)]; };
  const line = (i) => { pen.moveTo(...at(i)); pen.lineTo(...at(i * k)); };
  pen.clearRect(0, 0, size, size);
  pen.lineWidth = size / 900;
  pen.strokeStyle = "#a9c9c2"; pen.globalAlpha = 0.45; pen.beginPath(); pen.arc(middle, middle, radius, 0, 7); pen.stroke();
  pen.strokeStyle = "#5cc4b7"; pen.globalAlpha = n > 60 ? 0.62 : 0.9; pen.lineWidth = size / (n > 60 ? 800 : 420);
  pen.beginPath(); for (let i = 1; i < n; i++) line(i); pen.stroke();
  pen.globalAlpha = 1; pen.fillStyle = "#f4f7f2";
  const dot = size / (n > 90 ? 460 : 190);
  for (let i = 0; i < n; i++) { pen.beginPath(); pen.arc(...at(i), dot, 0, 7); pen.fill(); }
  // The hour 1 is followed in marigold.
  pen.strokeStyle = pen.fillStyle = "#ffb627"; pen.lineWidth = size / 260; pen.beginPath(); line(1); pen.stroke();
  for (const i of [1, k]) { pen.beginPath(); pen.arc(...at(i), size / 95, 0, 7); pen.fill(); }
};
const show = (real) => {
  const n = Number(hours.value), k = Number(factor.value), shared = divisor(k, n);
  document.querySelector("#hours-now").value = n; document.querySelector("#factor-now").value = k;
  draw(n, real ?? k);
  const text = shared === 1
    ? `${k} and ${n} share no divisor except 1, so every hour is reached once. Multiplying by ${k} can be undone.`
    : `${k} and ${n} share the divisor ${shared}, so only ${n / shared} of ${n} hours are reached. Multiplying by ${k} cannot be undone.`;
  if (says.textContent !== text) says.textContent = text;
};
// It moves slowly until somebody takes it, rests on each whole number, and stops out of sight.
const cycle = 2600, rest = 0.45;
const step = (now) => {
  if (taken) return;
  if (last !== undefined && seen && !document.hidden) {
    clock += Math.min(now - last, 50);
    const through = clock / cycle, whole = Math.floor(through), part = Math.max(0, (through - whole - rest) / (1 - rest));
    const k = 2 + (whole % 18), smooth = part * part * (3 - 2 * part), next = whole % 18 === 17 ? 2 : k + 1;
    factor.value = smooth < 0.5 ? k : next; show(k + (next - k) * smooth);
  }
  last = now; requestAnimationFrame(step);
};
let clock = 0;
for (const input of [hours, factor]) input.addEventListener("input", () => { taken = true; show(); });
new ResizeObserver(() => { fit(); show(); }).observe(canvas);
new IntersectionObserver(([entry]) => { seen = entry.isIntersecting; }).observe(canvas);
if (!taken) requestAnimationFrame(step);
