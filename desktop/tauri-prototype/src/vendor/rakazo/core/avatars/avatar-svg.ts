/* Vendored from Rakazo at bc27b42d7e90795f964dedb69f84bbfe762c6af0; see vendor/rakazo/UPSTREAM.md for Apache-2.0 licensing and local adaptations. */
/* Modified for TasselBot: local Vite resolution and compatibility changes are documented in UPSTREAM.md. */
export const path = (d: string, fill: string, paint: string) =>
  `<path d="${d}" fill="${fill}" ${paint}/>`;

export const ellipse = (
  x: number,
  y: number,
  rx: number,
  ry: number,
  fill: string,
  paint: string,
) => `<ellipse cx="${x}" cy="${y}" rx="${rx}" ry="${ry}" fill="${fill}" ${paint}/>`;

export function line(d: string, color: string, width: number, opacity?: number) {
  const finish = opacity === undefined ? "" : ` opacity="${opacity}" stroke-linecap="round"`;
  return path(d, "none", `stroke="${color}" stroke-width="${width}"${finish}`);
}

export const group = (transform: string, art: string) => `<g transform="${transform}">${art}</g>`;
export const pair = (art: string) => art + group("translate(200 0) scale(-1 1)", art);
