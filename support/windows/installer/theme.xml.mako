<?xml version="1.0" encoding="utf-8"?>
<%def name="mark()">
            <Billboard X="16" Y="16" Width="64" Height="64" Interval="60" Loop="yes">
% for at in range(frames):
                <Panel><ImageControl X="0" Y="0" Width="64" Height="64" ImageFile="current_${"%02d" % at}.png"/></Panel>
% endfor
            </Billboard>
</%def>
<%def name="still()">
            <ImageControl X="16" Y="16" Width="64" Height="64" ImageFile="logo.png"/>
</%def>
<%def name="header(text)">
            <Label X="16" Y="96" Width="-16" Height="30" FontId="2" DisablePrefix="yes">${text}</Label>
</%def>
<Theme xmlns="http://wixtoolset.org/schemas/v4/thmutil">
    <Font Id="0" Height="-12" Weight="500" Foreground="windowtext" Background="window">Segoe UI</Font>
    <Font Id="1" Height="-24" Weight="600" Foreground="windowtext">Segoe UI</Font>
    <Font Id="2" Height="-18" Weight="500" Foreground="windowtext">Segoe UI</Font>
    <Font Id="3" Height="-12" Weight="500" Foreground="windowtext" Background="window">Segoe UI</Font>

    <Window Width="485" Height="300" HexStyle="100a0000" FontId="0" Caption="#(loc.Caption)">
        <Label X="96" Y="32" Width="-16" Height="40" FontId="1" Visible="yes" DisablePrefix="yes">#(loc.Title)</Label>

        <Page Name="Help">
            ${still()}
            ${header("#(loc.HelpHeader)")}
            <Label X="16" Y="128" Width="-16" Height="-45" FontId="3" DisablePrefix="yes">#(loc.HelpText)</Label>
            <Button Name="HelpCloseButton" X="-16" Y="-16" Width="80" Height="26" TabStop="yes" FontId="0">
                <Text>#(loc.HelpCloseButton)</Text>
                <CloseWindowAction />
            </Button>
        </Page>
        <Page Name="Loading">
            ${mark()}
        </Page>
        <Page Name="Install">
            ${mark()}
            <Hypertext Name="EulaHyperlink" X="16" Y="112" Width="-16" Height="40" TabStop="yes" FontId="3" HideWhenDisabled="yes">#(loc.InstallLicenseLinkText)</Hypertext>
            <Checkbox Name="EulaAcceptCheckbox" X="16" Y="156" Width="-16" Height="20" TabStop="yes" FontId="3" HideWhenDisabled="yes">#(loc.InstallAcceptCheckbox)</Checkbox>
            <Button Name="OptionsButton" X="-192" Y="-16" Width="80" Height="26" TabStop="yes" FontId="0" VisibleCondition="NOT WixStdBASuppressOptionsUI">
                <Text>#(loc.InstallOptionsButton)</Text>
                <ChangePageAction Page="Options" />
            </Button>
            <Button Name="InstallButton" X="-104" Y="-16" Width="80" Height="26" TabStop="yes" FontId="0">#(loc.InstallInstallButton)</Button>
            <Button Name="InstallCancelButton" X="-16" Y="-16" Width="80" Height="26" TabStop="yes" FontId="0">
                <Text>#(loc.InstallCancelButton)</Text>
                <CloseWindowAction />
            </Button>
        </Page>
        <Page Name="Options">
            ${mark()}
            ${header("#(loc.OptionsHeader)")}
            <Label X="16" Y="136" Width="-16" Height="17" FontId="3" DisablePrefix="yes">#(loc.OptionsLocationLabel)</Label>
            <Editbox Name="InstallFolder" X="16" Y="157" Width="-104" Height="24" TabStop="yes" FontId="3" FileSystemAutoComplete="yes" />
            <Button Name="BrowseButton" X="-16" Y="156" Width="80" Height="26" TabStop="yes" FontId="3">
                <Text>#(loc.OptionsBrowseButton)</Text>
                <BrowseDirectoryAction VariableName="InstallFolder" />
            </Button>
            <Button Name="OptionsOkButton" X="-104" Y="-16" Width="80" Height="26" TabStop="yes" FontId="0">
                <Text>#(loc.OptionsOkButton)</Text>
                <ChangePageAction Page="Install" />
            </Button>
            <Button Name="OptionsCancelButton" X="-16" Y="-16" Width="80" Height="26" TabStop="yes" FontId="0">
                <Text>#(loc.OptionsCancelButton)</Text>
                <ChangePageAction Page="Install" Cancel="yes" />
            </Button>
        </Page>
        <Page Name="Progress">
            ${mark()}
            ${header("#(loc.ProgressHeader)")}
            <Label Name="OverallProgressPackageText" X="16" Y="136" Width="-16" Height="17" FontId="3" DisablePrefix="yes">#(loc.OverallProgressPackageText)</Label>
            <Progressbar Name="OverallCalculatedProgressbar" X="16" Y="160" Width="-16" Height="8" />
            <Button Name="ProgressCancelButton" X="-16" Y="-16" Width="80" Height="26" TabStop="yes" FontId="0">#(loc.ProgressCancelButton)</Button>
        </Page>
        <Page Name="Modify">
            ${mark()}
            ${header("#(loc.ModifyHeader)")}
            <Button Name="RepairButton" X="-192" Y="-16" Width="80" Height="26" TabStop="yes" FontId="0" HideWhenDisabled="yes">#(loc.ModifyRepairButton)</Button>
            <Button Name="UninstallButton" X="-104" Y="-16" Width="80" Height="26" TabStop="yes" FontId="0">#(loc.ModifyUninstallButton)</Button>
            <Button Name="ModifyCancelButton" X="-16" Y="-16" Width="80" Height="26" TabStop="yes" FontId="0">
                <Text>#(loc.ModifyCancelButton)</Text>
                <CloseWindowAction />
            </Button>
        </Page>
        <Page Name="Success">
            ${still()}
            <Label X="16" Y="96" Width="-16" Height="30" FontId="2" DisablePrefix="yes">
                <Text>#(loc.SuccessHeader)</Text>
                <Text Condition="WixBundleAction = 4">#(loc.SuccessUninstallHeader)</Text>
                <Text Condition="WixBundleAction = 6">#(loc.SuccessInstallHeader)</Text>
                <Text Condition="WixBundleAction = 7">#(loc.SuccessModifyHeader)</Text>
                <Text Condition="WixBundleAction = 8">#(loc.SuccessRepairHeader)</Text>
            </Label>
            <Label X="16" Y="136" Width="-16" Height="34" FontId="3" DisablePrefix="yes" VisibleCondition="WixStdBARestartRequired">#(loc.SuccessRestartText)</Label>
            <Button Name="LaunchButton" X="-104" Y="-16" Width="80" Height="26" TabStop="yes" FontId="0" HideWhenDisabled="yes">#(loc.SuccessLaunchButton)</Button>
            <Button Name="SuccessRestartButton" X="-104" Y="-16" Width="80" Height="26" TabStop="yes" FontId="0" HideWhenDisabled="yes">#(loc.SuccessRestartButton)</Button>
            <Button Name="SuccessCloseButton" X="-16" Y="-16" Width="80" Height="26" TabStop="yes" FontId="0">
                <Text>#(loc.SuccessCloseButton)</Text>
                <CloseWindowAction />
            </Button>
        </Page>
        <Page Name="Failure">
            ${still()}
            <Label X="16" Y="96" Width="-16" Height="30" FontId="2" DisablePrefix="yes">
                <Text>#(loc.FailureHeader)</Text>
                <Text Condition="WixBundleAction = 4">#(loc.FailureUninstallHeader)</Text>
                <Text Condition="WixBundleAction = 6">#(loc.FailureInstallHeader)</Text>
                <Text Condition="WixBundleAction = 7">#(loc.FailureModifyHeader)</Text>
                <Text Condition="WixBundleAction = 8">#(loc.FailureRepairHeader)</Text>
            </Label>
            <Hypertext Name="FailureLogFileLink" X="16" Y="130" Width="-16" Height="38" FontId="3" TabStop="yes" HideWhenDisabled="yes">#(loc.FailureHyperlinkLogText)</Hypertext>
            <Hypertext Name="FailureMessageText" X="28" Y="170" Width="-16" Height="34" FontId="3" TabStop="yes" HideWhenDisabled="yes" />
            <Label X="16" Y="-46" Width="-16" Height="17" FontId="3" DisablePrefix="yes" VisibleCondition="WixStdBARestartRequired">#(loc.FailureRestartText)</Label>
            <Button Name="FailureRestartButton" X="-104" Y="-16" Width="80" Height="26" TabStop="yes" FontId="0" HideWhenDisabled="yes">#(loc.FailureRestartButton)</Button>
            <Button Name="FailureCloseButton" X="-16" Y="-16" Width="80" Height="26" TabStop="yes" FontId="0">
                <Text>#(loc.FailureCloseButton)</Text>
                <CloseWindowAction />
            </Button>
        </Page>
    </Window>
</Theme>
