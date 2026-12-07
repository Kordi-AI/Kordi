import { navigateGroupMenu } from './groupMenuTransition';

const modes = ['contacts', 'link'] as const;
export type GroupAddPeopleMode = typeof modes[number];

export function GroupAddPeopleTabs({ mode, onSelect }: {
  mode: GroupAddPeopleMode;
  onSelect: (mode: GroupAddPeopleMode) => void;
}) {
  return (
    <div className="app-group-management-add-tabs" role="tablist" aria-label="Ways to add people">
      {modes.map((tab) => (
        <button
          key={tab}
          type="button"
          role="tab"
          aria-selected={mode === tab}
          onClick={(event) => {
            if (tab !== mode) navigateGroupMenu(event, () => onSelect(tab));
          }}
        >
          {tab === 'contacts' ? 'People' : 'Invite link'}
        </button>
      ))}
    </div>
  );
}
