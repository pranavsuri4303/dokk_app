<script lang="ts">
  import Input from '$components/atoms/Input.svelte';
  import Textarea from '$components/atoms/Textarea.svelte';
  import SearchField from '$components/molecules/SearchField.svelte';
  import Select from '$components/molecules/Select.svelte';
  import GallerySection from './GallerySection.svelte';
  import { SELECT_OPTIONS } from './fixtures';

  let inputValue = $state('Editable');
  let searchValue = $state('');
  let floatSearchValue = $state('');
  let textareaValue = $state('Notes');
  let selectValue = $state('flash');
</script>

<GallerySection id="fields" title="Fields">
  <div class="gallery__grid">
    <Input id="gallery-input" label="Input" bind:value={inputValue} />
    <Input id="gallery-empty" label="Title" placeholder="Name this chat" />
    <Input id="gallery-invalid" label="Invalid" value="Bad" invalid />
    <Input id="gallery-disabled" label="Disabled" value="Locked" disabled />
    <SearchField
      bind:value={searchValue}
      placeholder="Search"
      ariaLabel="Search gallery"
    />
    <SearchField
      bind:value={floatSearchValue}
      variant="float"
      label="Search"
      placeholder="Find a chat"
      ariaLabel="Search with floating label"
    />
    <Textarea id="gallery-notes" label="Notes" bind:value={textareaValue} />
    <Select
      bind:value={selectValue}
      options={SELECT_OPTIONS}
      ariaLabel="Model"
    />
  </div>
  <p class="gallery__muted">
    Input: {inputValue || 'empty'} · Search: {searchValue || 'empty'} · Model:
    {selectValue}
  </p>
</GallerySection>
