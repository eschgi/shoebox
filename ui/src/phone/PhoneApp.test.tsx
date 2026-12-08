import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { PhoneApp, type PhoneApi } from "./PhoneApp";
import { errorCode, refusal, type PhoneInfo, type Row, type Sender, type Snapshot } from "./sender";
import { phoneFormat, phoneLanguage } from "./words";

const INFO: PhoneInfo = {
  computer: "ANNA-PC",
  folder: "Pictures › From phone",
  filesFolder: "Downloads › From phone",
  password: false,
  allowed: true,
  chunkSize: 20 * 1024 * 1024,
  version: "0.1.1",
};

/** A sender that sends nothing: the test sets what it would show. */
class FakeSender implements Sender {
  rows: Row[] = [];
  added: File[] = [];
  allowed = 0;
  cleared = 0;
  restored = false;
  private listeners = new Set<() => void>();

  snapshot(): Snapshot {
    const done = this.rows.filter((row) => row.state === "sent").length;
    return {
      rows: this.rows,
      total: this.rows.length,
      done,
      failed: this.rows.filter((row) => row.state === "failed").length,
      ghosts: this.rows.filter((row) => row.state === "ghost").length,
      bytesTotal: this.rows.reduce((sum, row) => sum + row.size, 0),
      bytesDone: this.rows.reduce((sum, row) => sum + row.sent, 0),
      secondsLeft: 65,
      stalled: false,
      restored: this.restored,
    };
  }
  add(files: File[]) {
    this.added.push(...files);
  }
  allow() {
    this.allowed += 1;
  }
  retryFailed() {}
  skipGhosts() {}
  clear() {
    this.cleared += 1;
    this.rows = [];
    this.changed();
  }
  subscribe(listener: () => void) {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }
  dispose() {}
  changed() {
    for (const listener of this.listeners) {
      listener();
    }
  }
}

function fileRow(name: string, state: Row["state"], size = 4 * 1024 * 1024, sent = 0): Row {
  return { id: name, name, type: "image/heic", size, sent: state === "sent" ? size : sent, state, failure: null, data: null };
}

function start(info: Partial<PhoneInfo> = {}, answers: Partial<PhoneApi> = {}, languages = ["en-GB"]) {
  const sender = new FakeSender();
  const api: PhoneApi = {
    info: () => Promise.resolve({ ...INFO, ...info }),
    givePassword: () => Promise.resolve("accepted"),
    ...answers,
  };
  render(<PhoneApp api={api} makeSender={() => sender} languages={languages} />);
  return sender;
}

describe("the phone's page", () => {
  it("says where the files go and offers the phone's picker", async () => {
    const user = userEvent.setup();
    const sender = start();
    expect(await screen.findByRole("heading", { name: "Send to ANNA-PC" })).toBeInTheDocument();
    expect(screen.getByText("Pictures › From phone, in Shoebox’s timeline")).toBeInTheDocument();
    expect(screen.getByText("Downloads › From phone")).toBeInTheDocument();
    expect(screen.getByText("ANNA-PC")).toBeInTheDocument();
    const input = document.querySelector<HTMLInputElement>('input[type="file"]')!;
    expect(input).not.toHaveAttribute("accept");
    await user.upload(input, [
      new File(["x"], "IMG_1.HEIC", { type: "image/heic" }),
      new File(["%PDF"], "Boarding pass.pdf", { type: "application/pdf" }),
    ]);
    expect(sender.added.map((file) => file.name)).toEqual(["IMG_1.HEIC", "Boarding pass.pdf"]);
  });

  it("asks for the password, and lets the phone send once it is right", async () => {
    const user = userEvent.setup();
    let tries = 0;
    const sender = start(
      { password: true, allowed: false },
      { givePassword: (password) => Promise.resolve(++tries === 1 || password !== "girasole" ? "wrong" : "accepted") },
    );
    const field = await screen.findByLabelText("Password for ANNA-PC");
    const choose = screen.getByRole("button", { name: "Choose files" });
    expect(choose).toBeDisabled();
    await user.type(field, "girasole");
    await user.keyboard("{Enter}");
    expect(await screen.findByText("That is not the password.")).toBeInTheDocument();
    await user.keyboard("{Enter}");
    await screen.findByRole("button", { name: "Choose files" });
    expect(screen.queryByLabelText("Password for ANNA-PC")).not.toBeInTheDocument();
    expect(sender.allowed).toBe(1);
  });

  it("counts what is sent, in German, and says when all arrived", async () => {
    const sender = start({}, {}, ["de-CH", "en"]);
    await screen.findByRole("heading", { name: "An ANNA-PC senden" });
    act(() => {
      sender.rows = [fileRow("IMG_1.HEIC", "sent"), fileRow("IMG_2.HEIC", "sending", 4 * 1024 * 1024, 2 * 1024 * 1024), fileRow("IMG_3.MOV", "waiting")];
      sender.changed();
    });
    expect(screen.getByRole("heading", { name: "1 von 3 gesendet" })).toBeInTheDocument();
    expect(screen.getByText("Gesendet")).toBeInTheDocument();
    expect(screen.getByText("50 %")).toBeInTheDocument();
    expect(screen.getByText("Wartet")).toBeInTheDocument();
    expect(screen.getByText(/Noch etwa 1 Minute/)).toBeInTheDocument();

    act(() => {
      sender.rows = sender.rows.map((each) => fileRow(each.name, "sent"));
      sender.changed();
    });
    expect(screen.getByRole("heading", { name: "3 Dateien gesendet" })).toBeInTheDocument();
    await userEvent.setup().click(screen.getByRole("button", { name: "Weitere senden" }));
    expect(sender.cleared).toBe(1);
  });

  it("says so when Shoebox does not answer, and tries again", async () => {
    const user = userEvent.setup();
    let calls = 0;
    start({}, { info: () => (++calls === 1 ? Promise.reject(new Error("offline")) : Promise.resolve(INFO)) }, ["it"]);
    expect(await screen.findByRole("heading", { name: "Shoebox non risponde" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Riprova" }));
    expect(await screen.findByRole("heading", { name: "Invia a ANNA-PC" })).toBeInTheDocument();
  });

  it("sends a program as any other file", async () => {
    const sender = start();
    await screen.findByRole("heading", { name: "Send to ANNA-PC" });
    act(() => {
      sender.rows = [fileRow("Boarding pass.pdf", "sent"), fileRow("setup.exe", "sending", 4 * 1024 * 1024, 1024)];
      sender.changed();
    });
    // Its row tells its size, as the PDF's does, and nothing more.
    expect(screen.getAllByText("4 MB")).toHaveLength(2);
    expect(screen.queryByText(/asks first/)).not.toBeInTheDocument();
    act(() => {
      sender.rows = sender.rows.map((each) => fileRow(each.name, "sent"));
      sender.changed();
    });
    expect(screen.getByRole("heading", { name: "2 files sent" })).toBeInTheDocument();
    expect(
      screen.getByText("They are on ANNA-PC now: the photos and videos in Shoebox’s timeline, the rest in Downloads › From phone."),
    ).toBeInTheDocument();
    expect(screen.queryByText(/waits on ANNA-PC/)).not.toBeInTheDocument();
  });
});

describe("sending", () => {
  it("tells a refusal from what is worth trying again", () => {
    expect(errorCode('{"error":{"code":"no_space","message":"full"}}')).toBe("no_space");
    expect(errorCode("not json")).toBeUndefined();
    expect(refusal(415, "not_a_photo_or_video")).toBe("other");
    expect(refusal(413, "no_space")).toBe("noSpace");
    expect(refusal(413, "too_large_for_drive")).toBe("tooLargeForDrive");
    expect(refusal(403, "too_many_uploads")).toBe("tooMany");
    expect(refusal(400, "bad_request")).toBe("other");
    for (const status of [0, 409, 423, 500, 503]) {
      expect(refusal(status, undefined)).toBeNull();
    }
  });

  it("speaks the phone's language and counts sizes as the app does", () => {
    expect(phoneLanguage(["fr-FR", "it-CH"])).toBe("it");
    expect(phoneLanguage(["fr"])).toBe("en");
    expect(phoneFormat("en").bytes(3.1 * 1024 * 1024)).toBe("3.1 MB");
    expect(phoneFormat("de").bytes(310 * 1024 * 1024)).toBe("310 MB");
  });
});
