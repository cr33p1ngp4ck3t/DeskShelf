import type { EnvironmentInfo, InspectionResult, InstallRequest } from "../types";
import { DropZone } from "./DropZone";
import { InspectPanel } from "./InspectPanel";

interface InstallViewProps {
  inspection: InspectionResult | null;
  isDraggingOver: boolean;
  isInspecting: boolean;
  isInstalling: boolean;
  envInfo: EnvironmentInfo | null;
  onBrowseFile: () => void;
  onCancelInspection: () => void;
  onInstall: (req: InstallRequest) => void;
  onInstallArchive: (stagingId: string, destinationPath: string) => void;
}

export function InstallView({
  inspection,
  isDraggingOver,
  isInspecting,
  isInstalling,
  envInfo,
  onBrowseFile,
  onCancelInspection,
  onInstall,
  onInstallArchive,
}: InstallViewProps) {
  if (inspection) {
    return (
      <InspectPanel
        key={inspection.stagingId}
        inspection={inspection}
        envInfo={envInfo}
        isInstalling={isInstalling}
        onCancel={onCancelInspection}
        onInstall={onInstall}
        onInstallArchive={onInstallArchive}
      />
    );
  }

  return (
    <DropZone
      isDraggingOver={isDraggingOver}
      isBusy={isInspecting}
      onBrowseFile={onBrowseFile}
      envInfo={envInfo}
    />
  );
}
