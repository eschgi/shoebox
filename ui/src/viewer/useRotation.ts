// Rotating the photo in the viewer. It turns on the screen at once, by CSS; meanwhile Shoebox turns the photo itself,
// and the picture on the screen gives way to the turned one when that has loaded, so that nothing flickers. What is
// asked while a rotation is under way goes in one more after it, so that a file is written once for several presses.

import { useCallback, useRef, useState } from "react";
import type { ItemDetails } from "../api/types";
import { useI18n } from "../i18n/i18n";
import { errorText, useBackend, useToast } from "../state/app";

/** How long the photo turns on the screen (`.viewer-photo` in viewer.css). */
const TURN_MS = 200;

/** A photo's picture on the screen: the file as it was when the picture was loaded. */
export interface Picture {
  stamp: number;
  aspect: number;
  /** The original, where the WebView shows it and it is there. */
  original: string | null;
}

export interface Turning {
  picture: Picture;
  /** The quarter turns clockwise it is shown turned by. */
  turns: number;
}

/** Fetches and decodes a picture, so that an `<img>` shows it at once; one that fails is the `<img>`'s to deal with. */
async function loaded(source: string): Promise<void> {
  const image = new Image();
  image.src = source;
  // jsdom decodes nothing.
  await image.decode?.().catch(() => undefined);
}

/** `fetchDetails` reads a photo's details again, which the viewer then shows. */
export function useRotation(fetchDetails: (id: number) => Promise<ItemDetails>) {
  const backend = useBackend();
  const { t } = useI18n();
  const toast = useToast();
  const [turning, setTurning] = useState<ReadonlyMap<number, Turning>>(() => new Map());
  /** The quarter turns asked for and not yet sent, by photo; a photo is in it while it is being turned. */
  const asked = useRef(new Map<number, number>());

  /** Turns the photo, all that is asked for it, and says what the user would not see otherwise. */
  const turn = useCallback(
    async (id: number) => {
      const waiting = asked.current;
      let kept = false;
      try {
        for (let turns = waiting.get(id)!; turns !== 0; turns = waiting.get(id)!) {
          waiting.set(id, 0);
          const turnShown = new Promise((resolve) => setTimeout(resolve, TURN_MS));
          const report = await backend.rotate([id], turns);
          if (report.missing > 0) {
            toast.show({ message: t.rotated.missing(1), tone: "error" });
            break;
          }
          kept = report.kept > 0;
          const details = await fetchDetails(id);
          await Promise.all([
            turnShown,
            loaded(backend.thumbnailUrl(id, details.stamp, "preview")),
            details.viewable ? loaded(backend.originalUrl(details.path, details.stamp)) : undefined,
          ]);
        }
        if (kept) {
          toast.show({ message: t.rotationKept });
        }
      } catch (error) {
        toast.show({ message: errorText(t, error), tone: "error" });
      }
      waiting.delete(id);
      setTurning((previous) => new Map([...previous].filter(([each]) => each !== id)));
    },
    [backend, fetchDetails, t, toast],
  );

  /** Turns a photo, shown as `picture`, by quarter turns clockwise, counter-clockwise below 0. */
  const rotate = (id: number, picture: Picture, quarterTurns: number) => {
    setTurning((previous) => {
      const before = previous.get(id);
      return new Map(previous).set(id, {
        picture: before?.picture ?? picture,
        turns: (before?.turns ?? 0) + quarterTurns,
      });
    });
    const waiting = asked.current.get(id);
    asked.current.set(id, (waiting ?? 0) + quarterTurns);
    if (waiting === undefined) {
      void turn(id);
    }
  };

  return { turning, rotate };
}
