!ifndef MUELLE_PRIVACY_PAGE_INCLUDED
!define MUELLE_PRIVACY_PAGE_INCLUDED
!include nsDialogs.nsh

Var MuellePrivacyCheckbox

LangString MuellePrivacyTitle 1033 "Privacy"
LangString MuellePrivacyTitle 1034 "Privacidad"
LangString MuellePrivacyTitle 1036 "Confidentialité"
LangString MuellePrivacySubtitle 1033 "Optional connections and your preferences"
LangString MuellePrivacySubtitle 1034 "Conexiones opcionales y tus preferencias"
LangString MuellePrivacySubtitle 1036 "Connexions facultatives et préférences"
LangString MuellePrivacyBody 1033 "Muelle has no analytics or telemetry. Update checks contact GitHub. AI usage reads supported client credentials locally and sends authentication only to the corresponding provider (Anthropic, OpenAI, OpenCode, Google or Z.ai).$\r$\n$\r$\nWeather is off by default. Enabling it sends approximate coordinates to Open-Meteo; an authorized city lookup may use BigDataCloud. Selecting a wallpaper downloads it from GitHub. These services see your IP address.$\r$\n$\r$\nSettings and caches stay on your computer. You can change optional network features in Settings. Existing preferences are preserved."
LangString MuellePrivacyBody 1034 "Muelle no tiene analítica ni telemetría. Las actualizaciones consultan GitHub. El uso de IA lee las credenciales de clientes compatibles y envía la autenticación solo a su proveedor (Anthropic, OpenAI, OpenCode, Google o Z.ai).$\r$\n$\r$\nEl clima está apagado por defecto. Activarlo envía coordenadas aproximadas a Open-Meteo; obtener la ciudad con tu permiso puede usar BigDataCloud. Elegir un fondo lo descarga de GitHub. Estos servicios reciben tu IP.$\r$\n$\r$\nLos ajustes y la caché quedan en tu PC. Puedes cambiar estas funciones en Ajustes. Se conservan las preferencias existentes."
LangString MuellePrivacyBody 1036 "Muelle n'a ni analyse ni télémétrie. Les mises à jour consultent GitHub. L'usage IA lit les identifiants des clients compatibles et les envoie uniquement au fournisseur concerné (Anthropic, OpenAI, OpenCode, Google ou Z.ai).$\r$\n$\r$\nLa météo est désactivée par défaut. Son activation transmet des coordonnées approximatives à Open-Meteo ; la recherche autorisée de la ville peut utiliser BigDataCloud. Choisir un fond le télécharge depuis GitHub. Ces services voient votre IP.$\r$\n$\r$\nRéglages et caches restent sur votre PC. Ces fonctions se règlent dans Paramètres. Les choix existants sont conservés."
LangString MuellePrivacyLink 1033 "Full privacy policy and service policies"
LangString MuellePrivacyLink 1034 "Política completa y políticas de los servicios"
LangString MuellePrivacyLink 1036 "Politique complète et politiques des services"
LangString MuellePrivacyOfflineLabel 1033 "Disable automatic update checks and AI usage on first launch"
LangString MuellePrivacyOfflineLabel 1034 "Desactivar consultas automáticas de actualizaciones y uso de IA al iniciar"
LangString MuellePrivacyOfflineLabel 1036 "Désactiver les recherches automatiques de mises à jour et l'usage IA au démarrage"
LangString MuellePrivacyExisting 1033 "An existing configuration was found. Change these choices in Settings."
LangString MuellePrivacyExisting 1034 "Ya existe una configuración. Cambia estas opciones desde Ajustes."
LangString MuellePrivacyExisting 1036 "Une configuration existe déjà. Modifiez ces choix dans Paramètres."

Function MuellePrivacyPage
  IfSilent 0 +2
    Abort
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    Abort
  ${EndIf}
  !insertmacro MUI_HEADER_TEXT "$(MuellePrivacyTitle)" "$(MuellePrivacySubtitle)"
  nsDialogs::Create 1018
  Pop $R0
  ${If} $R0 == error
    Abort
  ${EndIf}
  ${NSD_CreateLabel} 0 0 100% 58% "$(MuellePrivacyBody)"
  Pop $R0
  ${NSD_CreateLink} 0 62% 100% 8% "$(MuellePrivacyLink)"
  Pop $R0
  ${NSD_OnClick} $R0 MuelleOpenPrivacyPolicy
  ${NSD_CreateCheckbox} 0 74% 100% 12% "$(MuellePrivacyOfflineLabel)"
  Pop $MuellePrivacyCheckbox
  ${If} ${FileExists} "$APPDATA\Muelle\config.json"
    EnableWindow $MuellePrivacyCheckbox 0
    ${NSD_CreateLabel} 0 87% 100% 12% "$(MuellePrivacyExisting)"
    Pop $R0
  ${ElseIf} $MuellePrivacyOffline = 1
    ${NSD_SetState} $MuellePrivacyCheckbox ${BST_CHECKED}
  ${EndIf}
  nsDialogs::Show
FunctionEnd

Function MuellePrivacyLeave
  ${NSD_GetState} $MuellePrivacyCheckbox $MuellePrivacyOffline
FunctionEnd

Function MuelleOpenPrivacyPolicy
  Pop $R0
  ExecShell "open" "https://muelle.crafter.run/privacy"
FunctionEnd
!endif
