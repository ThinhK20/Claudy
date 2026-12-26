import { getCurrentWindow } from "@tauri-apps/api/window";
import MainApp from "@/windows/MainApp";
import OverlayPage from "@/windows/OverlayPage";
import AssistantPage from "@/windows/AssistantPage";
import SelectionChipPage from "@/windows/SelectionChipPage";
import SelectionMenuPage from "@/windows/SelectionMenuPage";

function App() {
  switch (getCurrentWindow().label) {
    case "overlay":
      return <OverlayPage />;
    case "assistant":
      return <AssistantPage />;
    case "selection-menu":
      return <SelectionMenuPage />;
    case "selection-chip":
      return <SelectionChipPage />;
    default:
      return <MainApp />;
  }
}

export default App;
