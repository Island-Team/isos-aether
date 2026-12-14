import Folder from 'lucide-react/icons/folder';
import FolderOpen from 'lucide-react/icons/folder-open';

export function ExplorerFolderIcon(): React.ReactElement {
  return (
    <>
      <Folder className="explorer-folder-icon explorer-folder-icon--closed" aria-hidden="true" />
      <FolderOpen className="explorer-folder-icon explorer-folder-icon--open" aria-hidden="true" />
    </>
  );
}
