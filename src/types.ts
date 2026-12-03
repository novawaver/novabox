export type SendAs = {
  email: string;
  displayName: string;
  isDefault: boolean;
  isPrimary: boolean;
};

export type Account = {
  id: string;
  email: string;
  name: string;
  picture?: string | null;
  color: string;
  unread: number;
  signature: string;
  sendAs: SendAs[];
  /** The mail service: "gmail" (also when missing) or "privateemail". */
  provider?: string;
};

export const PRIVATE_EMAIL = "privateemail";

/** Whether an account is with Google, as opposed to a service signed in to with a password. */
export function isGoogle(account: Pick<Account, "provider"> | undefined): boolean {
  return !account?.provider || account.provider === "gmail";
}

/** What to call the mail service of these accounts in a sentence. */
export function serviceName(accounts: Pick<Account, "provider">[]): string {
  if (accounts.every((account) => isGoogle(account))) return "Gmail";
  if (accounts.every((account) => account.provider === PRIVATE_EMAIL)) return "Private Email";
  return "your mail services";
}

export type Label = {
  accountId: string;
  id: string;
  name: string;
  kind: string;
  color?: string | null;
  unread: number;
};

/** A label that exists only in Novabox on this PC, put on whole conversations of any account. */
export type LocalLabel = {
  id: string;
  name: string;
  color: string;
  /** Conversations under the label, and how many of them have unread mail. */
  total: number;
  unread: number;
};

export const LOCAL_LABEL_COLORS = ["#C9842A", "#2F7D6D", "#3D5A80", "#8A4E7A", "#C4535A", "#3E6B8A", "#6B7A2F", "#6B5B47"];

export type Address = {
  name: string;
  email: string;
};

export type AttachmentMeta = {
  id: string;
  filename: string;
  mimeType: string;
  size: number;
};

export type ThreadSummary = {
  accountId: string;
  accountEmail: string;
  accountColor: string;
  threadId: string;
  latestMessageId: string;
  fromName: string;
  fromEmail: string;
  subject: string;
  snippet: string;
  date: number;
  unread: boolean;
  starred: boolean;
  hasAttachments: boolean;
  messageCount: number;
  labelIds: string[];
  snoozeUntil?: number | null;
  scheduledId?: string | null;
  bodyHtml?: string | null;
  previewTo?: string | null;
  /** Ids of the Novabox labels on the conversation. */
  localLabelIds?: string[];
  /** Scheduled with Gmail's own "schedule send": `date` is when it goes out. Changed or cancelled in Gmail. */
  remoteScheduled?: boolean;
};

export type Template = {
  id: string;
  name: string;
  subject: string;
  html: string;
  updatedAt: number;
};

export type MessageDetail = {
  accountId: string;
  id: string;
  threadId: string;
  fromName: string;
  fromEmail: string;
  to: Address[];
  cc: Address[];
  bcc: Address[];
  subject: string;
  snippet: string;
  bodyHtml: string;
  bodyText: string;
  date: number;
  unread: boolean;
  starred: boolean;
  labelIds: string[];
  attachments: AttachmentMeta[];
  messageIdHeader: string;
  referencesHeader: string;
  draftId?: string | null;
};

export type ThreadDetail = {
  accountId: string;
  accountEmail: string;
  accountColor: string;
  threadId: string;
  subject: string;
  messages: MessageDetail[];
  scheduledId?: string;
  sendsAt?: number;
};

export type InboxTabs = {
  promotions: boolean;
  social: boolean;
  updates: boolean;
};

/** Accounts kept together in the account bar, with one combined inbox. */
export type AccountGroup = {
  id: string;
  name: string;
  accountIds: string[];
  collapsed: boolean;
};

export type Settings = {
  theme: string;
  density: string;
  readingPane: string;
  startWithWindows: boolean;
  imageAllowlist: string[];
  inboxTabs: InboxTabs;
  notifyInApp: boolean;
  notifyDesktop: boolean;
  notifyDesktopBackgroundOnly: boolean;
  /** "windows" for native toasts, "novabox" for Novabox's own corner pop-ups. */
  notifyStyle: string;
  popupCorner: string;
  popupMax: number;
  popupPreview: boolean;
  /** Shows each account's full address beside its icon in the account bar. */
  showAccountEmails: boolean;
  /** Top-level order of the account bar: account ids and group ids. */
  railOrder: string[];
  accountGroups: AccountGroup[];
  /** Accounts whose notifications are paused: no new-mail notices and no unread count. */
  mutedAccounts: string[];
};

export type FolderCounts = {
  inbox: number;
  inboxUnread: number;
  starred: number;
  drafts: number;
  primaryUnread: number;
  promotionsUnread: number;
  socialUnread: number;
  updatesUnread: number;
  spamUnread: number;
  snoozed: number;
  scheduled: number;
};

export type Mailbox = {
  accounts: Account[];
  labels: Label[];
  localLabels?: LocalLabel[];
  threads: ThreadSummary[];
  hasMore: boolean;
  total: number;
  counts: FolderCounts;
};

/** "label" is a label of the mail service; "local" is a Novabox label. Both use `labelId`. */
export type Folder = "inbox" | "starred" | "sent" | "drafts" | "snoozed" | "scheduled" | "spam" | "trash" | "label" | "local";
/** The inbox tabs. "unread" is Novabox's own: the unread mail of the whole inbox. */
export type Category = "all" | "primary" | "promotions" | "social" | "unread" | "updates";

export type MailQuery = {
  accountId: string | null;
  /** Set while a group's combined inbox is open; `accountId` is null then. */
  groupId: string | null;
  folder: Folder;
  labelId: string | null;
  category: Category;
  search: string;
  limit: number;
  offset: number;
};

export type ThreadTarget = {
  accountId: string;
  threadId: string;
};

export type ComposeFile = {
  filename: string;
  mimeType: string;
  dataBase64: string;
  size: number;
};

export type ComposeDraft = {
  localId: string;
  accountId: string;
  fromEmail: string;
  to: string;
  cc: string;
  bcc: string;
  showCc: boolean;
  subject: string;
  html: string;
  editorRev: number;
  attachments: ComposeFile[];
  threadId?: string;
  inReplyTo?: string;
  references?: string;
  draftId?: string;
  minimized: boolean;
  sending: boolean;
};

export type SendResult = {
  messageId: string;
  threadId: string;
  draftId?: string | null;
};

export type AppInfo = {
  version: string;
  dataDir: string;
  redirectUri: string;
  /** False when this build has no Google client ID baked in. */
  googleReady: boolean;
  /** True while a mailbox from an older version is being prepared, which holds up the list. */
  preparing?: boolean;
};

export const defaultInboxTabs: InboxTabs = {
  promotions: true,
  social: true,
  updates: false,
};

export const defaultSettings: Settings = {
  theme: "system",
  density: "default",
  readingPane: "none",
  startWithWindows: false,
  imageAllowlist: [],
  inboxTabs: defaultInboxTabs,
  notifyInApp: true,
  notifyDesktop: true,
  notifyDesktopBackgroundOnly: true,
  notifyStyle: "windows",
  popupCorner: "bottomRight",
  popupMax: 3,
  popupPreview: true,
  showAccountEmails: false,
  railOrder: [],
  accountGroups: [],
  mutedAccounts: [],
};

export const emptyCounts: FolderCounts = {
  inbox: 0,
  inboxUnread: 0,
  starred: 0,
  drafts: 0,
  primaryUnread: 0,
  promotionsUnread: 0,
  socialUnread: 0,
  updatesUnread: 0,
  spamUnread: 0,
  snoozed: 0,
  scheduled: 0,
};

export const initialQuery: MailQuery = {
  accountId: null,
  groupId: null,
  folder: "inbox",
  labelId: null,
  category: "primary",
  search: "",
  limit: 50,
  offset: 0,
};

export type Notice = {
  id: string;
  kind: string;
  title: string;
  body: string;
  accountId?: string | null;
  accountColor?: string | null;
  accountEmail?: string | null;
  threadId?: string | null;
  sender?: string | null;
};

/** A newer release found on the update feed. */
export type UpdateInfo = {
  version: string;
  currentVersion: string;
  notes: string | null;
  /** Release time as a Unix timestamp in seconds, when the feed had one. */
  dateUnix: number | null;
};

/** Progress of an update install, sent as the `update://progress` event. */
export type UpdateProgress = {
  phase: "downloading" | "installing";
  downloaded: number;
  /** Installer size, when the server sent one. */
  total: number | null;
};
