{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.services.athena;
  pkg = pkgs.callPackage ./package.nix { };
in
{
  options.services.athena = {
    enable = lib.mkEnableOption "Athena";
    databaseUrl = lib.mkOption {
      type = lib.types.str;
      default = "postgresql:///athena?host=/run/postgresql";
      description = ''
        Postgres connection string.

        See https://docs.rs/tokio-postgres/latest/tokio_postgres/config/struct.Config.html
        for details on the format
      '';
    };
    discordTokenFile = lib.mkOption {
      type = lib.types.pathWith {
        inStore = false;
        absolute = true;
      };
      example = "/etc/athena/discord_token.txt";
      description = ''
        Absolute path to Discord token on system.

        File can be named anything but must contain only the token.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    services.postgresql = {
      enable = true;
      ensureDatabases = [ "athena" ];
      ensureUsers = [
        {
          name = "athena";
          ensureDBOwnership = true;
        }
      ];
    };

    systemd.services.athena = {
      description = "Athena Discord Bot";

      after = [
        "network-online.target"
        "postgresql.target"
      ];
      requires = [ "postgresql.target" ];
      wants = [ "network-online.target" ];
      wantedBy = [ "multi-user.target" ];

      startLimitIntervalSec = 60;
      startLimitBurst = 2;

      serviceConfig = {
        Type = "notify";
        Restart = "on-failure";
        ExecStart = "${pkg}/bin/athena";

        LoadCredential = "token:${cfg.discordTokenFile}";

        RestartSec = 5;
        RestartSteps = 6;
        RestartMaxDelaySec = 600;

        # May also need to set StartLimits in the unit settings to cap
        # max restarts, else this will loop endlessly.
        # But if we're down because of (e.g) a network failure that'll be
        # helpful for getting us back online as soon as possible.

        TimeoutStopSec = 90;
        TimeoutStartSec = 30;
        WatchdogSec = 30;

        User = "athena";
        Group = "athena";
        DynamicUser = true;

        NoNewPrivileges = true;
        RestrictNamespaces = "cgroup ipc pid user cgroup net";
        KeyringMode = "private";
        ProtectSystem = "strict";
        ProtectHome = true;
        ProtectProc = "invisible";
        ProtectClock = true;
        ProtectKernelTunables = true;
        ProtectKernelModules = true;
        ProtectKernelLogs = true;
        ProtectControlGroups = true;
        RestrictSUIDSGID = true;
        PrivateDevices = true;
        SystemCallArchitectures = "native";
        MemoryDenyWriteExecute = true;
        ProtectHostname = true;
        LockPersonality = true;
        RestrictRealtime = true;
      };

      environment = {
        DATABASE_URL = cfg.databaseUrl;
      };
    };

  };
}
