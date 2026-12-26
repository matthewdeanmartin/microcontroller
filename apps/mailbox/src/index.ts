import { app } from './app';

export { Mailbox } from './mailbox';

export default { fetch: app.fetch } satisfies ExportedHandler<Env>;
