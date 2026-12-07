<script lang="ts">
  interface Props {
    initialUsername?: string;
    initialPassword?: string;
    initialRemember?: boolean;
    loading: boolean;
    error: string | null;
    onSubmit: (username: string, password: string, remember: boolean) => void;
  }

  let {
    initialUsername = "",
    initialPassword = "",
    initialRemember = true,
    loading,
    error,
    onSubmit
  }: Props = $props();

  let username = $state("");
  let password = $state("");
  let remember = $state(true);
  let showPassword = $state(false);

  $effect(() => {
    if (!username && initialUsername) username = initialUsername;
    if (!password && initialPassword) password = initialPassword;
    remember = initialRemember;
  });

  function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    if (!username.trim() || !password || loading) return;
    onSubmit(username.trim(), password, remember);
  }
</script>

<main class="min-h-screen bg-[#f8f8f7] flex flex-col items-center justify-center px-4 py-12">
  <div class="w-full max-w-sm bg-white border border-[#e4e4e7] rounded-xl p-6 sm:p-7">
    <div class="mb-6">
      <div class="flex items-center justify-between">
        <h1 class="text-xl font-semibold tracking-[-0.02em] text-[#18181b]">at-sim</h1>
        <span class="text-xs font-medium text-[#71717a]">SJCET Etlab</span>
      </div>
      <p class="mt-1.5 text-sm text-[#52525b]">
        Sign in with your Etlab credentials to load your timetable and attendance.
      </p>
    </div>

    {#if error}
      <div
        role="alert"
        class="mb-4 rounded-lg border border-[#fecaca] bg-[#fef2f2] px-3.5 py-2.5 text-sm text-[#991b1b]"
      >
        {error}
      </div>
    {/if}

    <form onsubmit={handleSubmit} class="space-y-4">
      <div>
        <label for="etlab-user" class="block text-xs font-medium text-[#52525b] mb-1.5">
          Etlab Username
        </label>
        <input
          id="etlab-user"
          type="text"
          autocomplete="username"
          required
          bind:value={username}
          placeholder="e.g. 24cs044"
          class="w-full rounded-lg border border-[#d4d4d8] bg-white px-3 py-2 text-sm text-[#18181b] placeholder:text-[#a1a1aa] focus:border-[#2563eb] focus:outline-none focus:ring-2 focus:ring-[#2563eb]/20"
        />
      </div>

      <div>
        <label for="etlab-pass" class="block text-xs font-medium text-[#52525b] mb-1.5">
          Password
        </label>
        <div class="relative">
          <input
            id="etlab-pass"
            type={showPassword ? "text" : "password"}
            autocomplete="current-password"
            required
            bind:value={password}
            placeholder="Enter your password"
            class="w-full rounded-lg border border-[#d4d4d8] bg-white px-3 py-2 pr-14 text-sm text-[#18181b] placeholder:text-[#a1a1aa] focus:border-[#2563eb] focus:outline-none focus:ring-2 focus:ring-[#2563eb]/20"
          />
          <button
            type="button"
            onclick={() => (showPassword = !showPassword)}
            class="absolute right-2.5 top-1/2 -translate-y-1/2 text-xs font-medium text-[#52525b] hover:text-[#18181b] px-1.5 py-0.5 rounded"
          >
            {showPassword ? "Hide" : "Show"}
          </button>
        </div>
      </div>

      <label class="flex items-start gap-2.5 select-none">
        <input
          type="checkbox"
          bind:checked={remember}
          class="mt-0.5 h-4 w-4 rounded border-[#d4d4d8] text-[#2563eb] focus:ring-[#2563eb]"
        />
        <span class="text-xs leading-relaxed text-[#52525b]">
          Save credentials in this browser for one-tap syncing. Credentials are never stored on the server.
        </span>
      </label>

      <button
        type="submit"
        disabled={loading || !username.trim() || !password}
        class="w-full rounded-lg bg-[#2563eb] px-4 py-2.5 text-sm font-medium text-white transition-colors duration-150 hover:bg-[#1d4ed8] disabled:opacity-50 disabled:cursor-not-allowed focus:outline-none focus:ring-2 focus:ring-[#2563eb]/40"
      >
        {loading ? "Syncing with Etlab…" : "Sign in & Sync"}
      </button>
    </form>
  </div>
</main>
