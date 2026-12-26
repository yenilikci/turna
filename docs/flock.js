// What turna 0.1.0 prints for nine made-up repositories. The page reads the
// formation of the cranes from it.
export const OUTPUT = {
  tokens: `@acme/tokens 1.4.0 is in tokens

Depend on it, in release order. One step can go out together:
  1.  @acme/charts 1.2.0  charts
      @acme/ui 1.8.0      ui
  2.  @acme/form 1.3.1    form
      @acme/table 1.0.4   table

Only use it, so there is nothing to release:
  app   .
  site  .`,
  icons: `@acme/icons 1.1.2 is in icons

Depend on it, in release order. One step can go out together:
  1.  @acme/ui 1.8.0     ui
  2.  @acme/form 1.3.1   form
      @acme/table 1.0.4  table

Only use it, so there is nothing to release:
  app   .
  site  .`,
  ui: `@acme/ui 1.8.0 is in ui

Depend on it, in release order. One step can go out together:
  1.  @acme/form 1.3.1   form
      @acme/table 1.0.4  table

Only use it, so there is nothing to release:
  app   .
  site  .`,
  form: `@acme/form 1.3.1 is in form

Only use it, so there is nothing to release:
  app  .`,
  table: `@acme/table 1.0.4 is in table

Only use it, so there is nothing to release:
  app  .`,
  charts: `@acme/charts 1.2.0 is in charts

Only use it, so there is nothing to release:
  site  .`,
  query: `@acme/query 2.0.0 is in query

Only use it, so there is nothing to release:
  app  .`,
};
