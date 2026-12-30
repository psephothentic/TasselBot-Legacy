/* Vendored from Rakazo at bc27b42d7e90795f964dedb69f84bbfe762c6af0; see vendor/rakazo/UPSTREAM.md for Apache-2.0 licensing and local adaptations. */
declare module "linkify-it" {
  interface LinkifyItInstance {
    set(options: { fuzzyLink?: boolean; fuzzyEmail?: boolean; fuzzyIP?: boolean }): this;
    add(schema: string, definition: null): this;
    match(
      text: string,
    ): Array<{ index: number; lastIndex: number; raw: string; url: string }> | null;
  }

  interface LinkifyItConstructor {
    new (): LinkifyItInstance;
  }

  const LinkifyIt: LinkifyItConstructor;
  export default LinkifyIt;
}

