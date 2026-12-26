import { describe, expect, it } from "vitest";
import { LANGUAGES, languageChoices } from "@/lib/languages";

describe("languageChoices", () => {
  it("puts the default first without repeating it", () => {
    const choices = languageChoices("Japanese");
    expect(choices[0]).toBe("Japanese");
    expect(choices.filter((l) => l === "Japanese")).toHaveLength(1);
    expect(choices).toHaveLength(LANGUAGES.length);
  });

  it("keeps a default that isn't in the list", () => {
    expect(languageChoices("Esperanto")).toEqual(["Esperanto", ...LANGUAGES]);
  });
});
