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
import { languageChoices } from "@/lib/languages";
import type { SelectionMenuSettings } from "@/lib/settings-store";

interface SelectionMenuCardProps {
  value: SelectionMenuSettings;
  /** Persist a change; the parent owns error handling and the reload on failure. */
  onChange: (patch: Partial<SelectionMenuSettings>) => void;
}

export function SelectionMenuCard({ value, onChange }: SelectionMenuCardProps) {
  return (
    <Card>
      <CardHeader>
        <CardTitle>Selection menu</CardTitle>
        <CardDescription>
          Select text in any app and press the shortcut to translate it or ask about it.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-5">
        <div>
          <Label>Shortcut</Label>
          <p className="text-muted-foreground mb-2 text-sm">
            Opens the menu at your cursor. Clear it to turn the menu off.
          </p>
          <ShortcutInput
            value={value.shortcut}
            onChange={(shortcut) => onChange({ shortcut })}
            forSelectionMenu
          />
        </div>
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
