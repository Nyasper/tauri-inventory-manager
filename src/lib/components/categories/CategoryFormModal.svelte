<script lang="ts">
  import Modal from "#lib/components/ui/Modal.svelte";
  import CategoryEditor from "#lib/components/categories/CategoryEditor.svelte";
  import { modalService } from "#lib/services/modal.service.svelte.js";
  import { newCategoryDraft, type CategoryDraft } from "#lib/category-draft.js";

  let { onCreated }: { onCreated?: (id: number) => void } = $props();

  const initialDraft = newCategoryDraft();
  let draft = $state<CategoryDraft>(newCategoryDraft());
  let saving = $state(false);

  const dirty = $derived(JSON.stringify(draft) !== JSON.stringify(initialDraft));

  function handleSaved(id: number) {
    onCreated?.(id);
    modalService.close();
  }
</script>

<Modal
  title="Nueva categoría"
  onClose={() => modalService.close()}
  hasUnsavedChanges={dirty}
  isBusy={saving}
  width="md"
>
  <CategoryEditor
    bind:draft
    bind:saving
    onSaved={handleSaved}
    onCancel={() => modalService.requestClose()}
  />
</Modal>
