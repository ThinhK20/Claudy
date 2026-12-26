import { useEffect, useState } from "react";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { ShortcutInput } from "@/components/shortcut-input";
import { ToggleRow } from "@/components/toggle-row";
import { autoSelectSupported } from "@/lib/selection-chip-api";
import { languageChoices } from "@/lib/languages";
import type { SelectionMenuSettings } from "@/lib/settings-store";

interface SelectionMenuCardProps {
  value: SelectionMenuSettings;
  /** Persist a change; the parent owns error handling and the reload on failure. */
  onChange: (patch: Partial<SelectionMenuSettings>) => void;
}

export function SelectionMenuCard({ value, onChange }: SelectionMenuCardProps) {
  const [canAutoShow, setCanAutoShow] = useState(false);
  useEffect(() => {
    autoSelectSupported().then(setCanAutoShow).catch(() => {});
  }, []);

  return (
    <Card>
      <CardHeader>
        <CardTitle>Selection menu</CardTitle>
        <CardDescription>
          Select text in any app, then translate it or ask about it.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-5">
        <div>
          <Label>Shortcut</Label>
          <p className="text-muted-foreground mb-2 text-sm">
            Opens the menu at your cursor. Clear it if you don't want a shortcut.
          </p>
          <ShortcutInput
            value={value.shortcut}
            onChange={(shortcut) => onChange({ shortcut })}
            forSelectionMenu
          />
        </div>
        {canAutoShow && (
          <ToggleRow
            label="Show an icon when I select text"
            description="A small Claudy icon appears beside text you select with the mouse. Click it to open the menu. Some apps don't share their text this way; use the shortcut there."
            checked={value.autoShow}
            onChange={(autoShow) => onChange({ autoShow })}
          />
        )}
        <div className="flex items-center justify-between gap-4">
          <div>
            <Label>Translate to</Label>
            <p className="text-muted-foreground text-sm">
              The language at the top of the menu. You can pick another one each time.
            </p>
          </div>
          <Select
            value={value.targetLanguage}
            onValueChange={(targetLanguage) => onChange({ targetLanguage })}
          >
            <SelectTrigger className="w-52" aria-label="Translate to">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {languageChoices(value.targetLanguage).map((l) => (
                <SelectItem key={l} value={l}>
                  {l}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
      </CardContent>
    </Card>
  );
}
