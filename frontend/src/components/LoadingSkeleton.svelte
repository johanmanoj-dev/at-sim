<script lang="ts">
  interface Props {
    username: string;
    onCancel: () => void;
  }

  let { username, onCancel }: Props = $props();
</script>

<div class="min-h-screen bg-[#f8f8f7]">
  <!-- TopBar Shell -->
  <header class="sticky top-0 z-30 border-b border-[#e4e4e7] bg-white">
    <div class="mx-auto flex max-w-7xl items-center justify-between gap-4 px-4 sm:px-6 h-14">
      <div class="flex items-center gap-6">
        <div class="flex items-center gap-2.5">
          <span class="text-base font-semibold tracking-[-0.02em] text-[#18181b]">at-sim</span>
          <div class="h-6 w-24 animate-pulse rounded-md bg-[#f1f1ee]"></div>
        </div>

        <nav aria-label="Primary" class="flex items-center">
          <span class="relative flex h-14 items-center px-1 text-sm font-medium text-[#18181b]">
            Attendance
            <span class="absolute inset-x-0 bottom-0 h-0.5 bg-[#2563eb]"></span>
          </span>
        </nav>
      </div>

      <div class="flex items-center gap-3">
        <span class="text-xs font-medium text-[#52525b]">Syncing…</span>
        <div class="hidden sm:flex items-center border-l border-[#e4e4e7] pl-3">
          <span class="text-xs font-medium text-[#18181b] tracking-wide uppercase">
            {username}
          </span>
        </div>
        <button
          type="button"
          onclick={onCancel}
          class="rounded-lg px-2.5 py-1.5 text-xs font-medium text-[#52525b] hover:bg-[#f1f1ee] hover:text-[#18181b]"
        >
          Cancel
        </button>
      </div>
    </div>
  </header>

  <main class="mx-auto max-w-7xl px-4 sm:px-6 py-6 space-y-8">
    <!-- Subject Attendance Skeleton -->
    <section aria-label="Loading subject attendance" class="space-y-4">
      <div class="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h2 class="text-lg font-semibold tracking-[-0.015em] text-[#18181b]">
            Subject Attendance
          </h2>
          <p class="text-xs text-[#71717a] mt-0.5">Fetching attendance with Duty Leave…</p>
        </div>

        <div class="flex items-center gap-4 rounded-lg border border-[#e4e4e7] bg-white px-4 py-2.5">
          <div class="space-y-1.5">
            <div class="h-2.5 w-10 animate-pulse rounded bg-[#e4e4e7]"></div>
            <div class="h-5 w-24 animate-pulse rounded bg-[#f1f1ee]"></div>
          </div>
          <div class="h-7 w-px bg-[#e4e4e7]"></div>
          <div class="h-3.5 w-28 animate-pulse rounded bg-[#f1f1ee]"></div>
        </div>
      </div>

      <div class="overflow-hidden rounded-xl border border-[#e4e4e7] bg-white divide-y divide-[#e4e4e7]">
        {#each [1, 2, 3, 4, 5, 6] as row (row)}
          <div class="flex items-center justify-between gap-4 px-4 py-3">
            <div class="space-y-2 flex-1 min-w-0">
              <div class="h-4 w-3/5 max-w-xs animate-pulse rounded bg-[#e4e4e7]"></div>
              <div class="h-3 w-24 animate-pulse rounded bg-[#f1f1ee]"></div>
            </div>
            <div class="flex items-center gap-6 shrink-0">
              <div class="hidden sm:block h-4 w-12 animate-pulse rounded bg-[#f1f1ee]"></div>
              <div class="h-4 w-14 animate-pulse rounded bg-[#e4e4e7]"></div>
              <div class="hidden sm:block h-3.5 w-16 animate-pulse rounded bg-[#f1f1ee]"></div>
            </div>
          </div>
        {/each}
      </div>
    </section>

    <!-- Attendance Calendar Skeleton -->
    <section aria-label="Loading attendance calendar" class="space-y-4">
      <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <h2 class="text-lg font-semibold tracking-[-0.015em] text-[#18181b]">
            Attendance Calendar
          </h2>
          <p class="text-xs text-[#71717a] mt-0.5">Loading timetable and monthly grid…</p>
        </div>

        <div class="flex items-center gap-2">
          <div class="h-9 w-28 animate-pulse rounded-lg bg-[#e4e4e7]"></div>
          <div class="h-9 w-20 animate-pulse rounded-lg bg-[#e4e4e7]"></div>
          <div class="h-9 w-24 animate-pulse rounded-lg bg-[#e4e4e7]"></div>
        </div>
      </div>

      <div class="overflow-hidden rounded-xl border border-[#e4e4e7] bg-white divide-y divide-[#e4e4e7]">
        {#each [1, 2, 3, 4, 5] as day (day)}
          <div class="p-3 grid grid-cols-2 sm:grid-cols-8 gap-2">
            <div class="col-span-2 sm:col-span-1 flex items-center">
              <div class="h-4 w-14 animate-pulse rounded bg-[#e4e4e7]"></div>
            </div>
            {#each [1, 2, 3, 4, 5, 6, 7] as p (p)}
              <div class="h-12 animate-pulse rounded border border-[#f1f1ee] bg-[#f8f8f7]"></div>
            {/each}
          </div>
        {/each}
      </div>
    </section>
  </main>
</div>
