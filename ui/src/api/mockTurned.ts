// The stand-in photos of the mock, turned: what the core's thumbnails and a turned file show, drawn once for each photo
// and rotation and kept in memory. jsdom draws nothing: there the address alone tells the rotation.

const drawn = new Map<string, string>();

/** The address of a stand-in photo turned by quarter turns clockwise, once `draw` has drawn it. */
export function turnedUrl(photo: string, turns: number): string {
  const url = `/photos/${photo}.jpg`;
  return turns === 0 ? url : (drawn.get(`${photo}/${turns}`) ?? `${url}?turned=${turns}`);
}

/** Draws a stand-in photo turned, so that `turnedUrl` has it to show. */
export async function drawTurned(photo: string, turns: number): Promise<void> {
  const key = `${photo}/${turns}`;
  if (turns === 0 || drawn.has(key) || typeof createImageBitmap === "undefined") {
    return;
  }
  const picture = await createImageBitmap(await (await fetch(`/photos/${photo}.jpg`)).blob());
  const canvas = document.createElement("canvas");
  canvas.width = turns % 2 === 1 ? picture.height : picture.width;
  canvas.height = turns % 2 === 1 ? picture.width : picture.height;
  const context = canvas.getContext("2d");
  if (!context) {
    return;
  }
  context.translate(canvas.width / 2, canvas.height / 2);
  context.rotate((turns * Math.PI) / 2);
  context.drawImage(picture, -picture.width / 2, -picture.height / 2);
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, "image/jpeg", 0.9));
  if (blob) {
    drawn.set(key, URL.createObjectURL(blob));
  }
}
