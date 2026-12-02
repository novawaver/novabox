import { useState } from "react";
import { newId } from "../demo";
import { moveAccount, normalizeRail, patchGroup, type RailLayout } from "../rail";
import { Overlay } from "./Dialogs";
import { useMail } from "../state/MailProvider";
import type { Account, AccountGroup } from "../types";

/**
 * Everything about account groups in one place: make a group, name it, choose its accounts,
 * delete it. Each change is saved as it is made. The account bar's drag and drop and
 * right-click menus do the same things; this is the way that doesn't have to be discovered.
 */
export function GroupsDialog() {
  const mail = useMail();
  const [name, setName] = useState("");
  const layout = normalizeRail(mail.accounts, mail.settings);
  const groups = layout.accountGroups;
  const clean = name.trim();
  const taken = groups.some((group) => group.name.toLowerCase() === clean.toLowerCase());
  const close = () => mail.setGroupsOpen(false);

  const create = () => {
    if (!clean || taken) return;
    const group: AccountGroup = { id: newId("group"), name: clean, accountIds: [], collapsed: false };
    mail.updateRail((current) => ({ railOrder: [...current.railOrder, group.id], accountGroups: [...current.accountGroups, group] }));
    setName("");
  };

  return (
    <Overlay title="Account groups" onClose={close}>
      <div className="space-y-4 text-sm">
        <p className="leading-6 text-muted">
          A group keeps accounts together in the account bar and gives them one combined inbox. An account can be in one group at a time.
        </p>
        {mail.accounts.length === 0 && <p className="rounded-xl bg-selected p-3">Add an account first, then group it here.</p>}
        {groups.length === 0 && mail.accounts.length > 0 && <p className="text-muted">No groups yet. Name one below to start.</p>}
        {groups.map((group) => (
          <GroupCard key={group.id} group={group} layout={layout} accounts={mail.accounts} />
        ))}
        <form
          className="flex items-start gap-2 border-t border-line pt-4"
          onSubmit={(event) => {
            event.preventDefault();
            create();
          }}
        >
          <div className="min-w-0 flex-1">
            <input className="field" maxLength={40} placeholder="New group name" aria-label="New group name" value={name} onChange={(event) => setName(event.target.value)} />
            {clean && taken && <p className="mt-1 text-danger">There is already a group with that name.</p>}
          </div>
          <button type="submit" className="shrink-0 rounded-full bg-accent px-4 py-2 font-semibold text-accent-ink disabled:opacity-50" disabled={!clean || taken}>
            Create group
          </button>
        </form>
        <div className="flex justify-end">
          <button type="button" className="rounded-full px-4 py-2" onClick={close}>Done</button>
        </div>
      </div>
    </Overlay>
  );
}

function GroupCard({ group, layout, accounts }: { group: AccountGroup; layout: RailLayout; accounts: Account[] }) {
  const mail = useMail();
  const [name, setName] = useState(group.name);
  // Saved when the field is left or Enter is pressed, not on every keystroke.
  const rename = () => {
    const clean = name.trim();
    if (!clean) setName(group.name);
    else if (clean !== group.name) mail.updateRail((current) => patchGroup(current, group.id, { name: clean }));
  };
  const groupOf = (accountId: string) => layout.accountGroups.find((item) => item.accountIds.includes(accountId));
  return (
    <section className="rounded-xl border border-line p-3" aria-label={`Group ${group.name}`}>
      <div className="flex items-center gap-2">
        <input
          className="field font-semibold"
          maxLength={40}
          aria-label="Group name"
          value={name}
          onChange={(event) => setName(event.target.value)}
          onBlur={rename}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              event.currentTarget.blur();
            }
          }}
        />
        <button
          type="button"
          className="shrink-0 rounded-full border border-line px-3 py-1.5 hover:bg-hover disabled:opacity-50"
          disabled={group.accountIds.length === 0}
          onClick={() => {
            mail.setGroupsOpen(false);
            mail.selectGroup(group.id);
          }}
        >
          Open inbox
        </button>
        <button
          type="button"
          className="shrink-0 rounded-full px-3 py-1.5 text-danger hover:bg-hover"
          title="Delete the group. Its accounts stay in Novabox."
          onClick={() => mail.removeGroup(group.id)}
        >
          Delete
        </button>
      </div>
      <div className="mt-3 space-y-1.5">
        {accounts.map((account) => {
          const owner = groupOf(account.id);
          const here = owner?.id === group.id;
          return (
            <label key={account.id} className="flex items-center gap-2">
              <input
                type="checkbox"
                checked={here}
                onChange={() => mail.updateRail((current) => moveAccount(current, account.id, { groupId: here ? null : group.id, before: null }))}
              />
              <span className="h-2.5 w-2.5 shrink-0 rounded-full" style={{ background: account.color }} aria-hidden />
              <span className="min-w-0 truncate">{account.email}</span>
              {owner && !here && <span className="shrink-0 text-xs text-muted">in {owner.name}</span>}
            </label>
          );
        })}
      </div>
    </section>
  );
}
