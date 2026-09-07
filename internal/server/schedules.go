package server

import (
	"errors"

	"github.com/ThisIsHyum/OpenScheduleApi/internal/domain"
	"github.com/ThisIsHyum/OpenScheduleApi/internal/dto"
	"github.com/ThisIsHyum/OpenScheduleApi/internal/filters"
	"github.com/ThisIsHyum/OpenScheduleApi/internal/repository"
	"github.com/ThisIsHyum/OpenScheduleApi/internal/service"
	"github.com/gofiber/fiber/v3"
	"github.com/sirupsen/logrus"
)

const (
	schedulesByCollegeID = "/colleges/:collegeId/schedules"
	schedulesByCampusID  = "/campuses/:campusId/schedules"
	schedulesByGroupID   = "/groups/:groupId/schedules"
)

type ScheduleHandler struct {
	scheduleService *service.ScheduleService
	logger          *logrus.Logger
}

func NewScheduleHandler(app *fiber.App,
	repos repository.Repos,
	logger *logrus.Logger) {
	handler := ScheduleHandler{
		scheduleService: service.NewScheduleService(
			repos.ScheduleRepo, repos.CallRepo, repos.CollegeRepo,
			repos.CampusRepo),
		logger: logger}
	app.Get(schedulesByCollegeID, handler.GetSchedulesByCollegeID)
	app.Get(schedulesByCampusID, handler.GetSchedulesByCampusID)
	app.Get(schedulesByGroupID, handler.GetSchedulesByGroupID)
}

// @Summary get schedules by college ID
// @Description get schedules by college ID
// @Tags schedules
// @Produce json
// @Param collegeId path  int    true  "College ID"
// @Param date query string false "Specific date (yyyy-mm-dd)"
// @Param week query string false "Week of schedules" Enums(previous,current,next)
// @Param weekday query string false "Weekday of schedules" Enums(Sunday,Monday,Tuesday,Wednesday,Thursday,Friday,Saturday)
// @Param day query string false "Relative day" Enums(today,tomorrow)
// @Param title query string false "like title of lessons"
// @Param teacher query string false "like teacher of lessons"
// @Param cabinet query string false "like cabinet of lessons"
// @Success 200 {array}  dto.ScheduleResponse
// @Failure 400 {object} dto.ErrorResponse
// @Failure 404 {object} dto.ErrorResponse
// @Failure 500 {object} dto.ErrorResponse
// @Router /colleges/{collegeId}/schedules [get]
func (h ScheduleHandler) GetSchedulesByCollegeID(ctx fiber.Ctx) error {
	filter, err := h.getFilter(ctx)
	if err != nil {
		return dto.NewErrorResponse(err.Error(), fiber.StatusBadRequest).Send(ctx)
	}

	id := fiber.Params[uint](ctx, "collegeId")
	if id == 0 {
		return dto.NewErrorResponse("invalid collegeId", fiber.StatusBadRequest).Send(ctx)
	}

	schedules, err := h.scheduleService.GetSchedulesByCollegeID(ctx, id, filter)
	if errors.Is(err, domain.ErrNotFound) {
		return dto.NewErrorResponse("college not found", fiber.StatusNotFound).Send(ctx)
	}
	if err != nil {
		h.logger.WithError(err).Error("failed to get schedules")
		return dto.NewErrorResponse("internal server error", fiber.StatusInternalServerError).Send(ctx)
	}
	return ctx.JSON(schedules)
}

// @Summary get schedules by campus ID
// @Description get schedules by campus ID
// @Tags schedules
// @Produce json
// @Param campusId path  int    true  "Campus ID"
// @Param date query string false "Specific date (yyyy-mm-dd)"
// @Param week query string false "Week of schedules" Enums(previous,current,next)
// @Param weekday query string false "Weekday of schedules" Enums(Sunday,Monday,Tuesday,Wednesday,Thursday,Friday,Saturday)
// @Param day query string false "Relative day" Enums(today,tomorrow)
// @Param title query string false "Like title of lessons"
// @Param teacher query string false "Like teacher of lessons"
// @Param cabinet query string false "Like cabinet of lessons"
// @Success 200 {array}  dto.ScheduleResponse
// @Failure 400 {object} dto.ErrorResponse
// @Failure 404 {object} dto.ErrorResponse
// @Failure 500 {object} dto.ErrorResponse
// @Router /campuses/{campusId}/schedules [get]
func (h ScheduleHandler) GetSchedulesByCampusID(ctx fiber.Ctx) error {
	filter, err := h.getFilter(ctx)
	if err != nil {
		return dto.NewErrorResponse(err.Error(), fiber.StatusBadRequest).Send(ctx)
	}

	id := fiber.Params[uint](ctx, "campusId")
	if id == 0 {
		return dto.NewErrorResponse("invalid campusId", fiber.StatusBadRequest).Send(ctx)
	}

	schedules, err := h.scheduleService.GetSchedulesByCampusID(ctx, id, filter)
	if err == domain.ErrNotFound {
		return dto.NewErrorResponse("campus not found", fiber.StatusNotFound).Send(ctx)
	}
	if err != nil {
		h.logger.WithError(err).Error("failed to get schedules")
		return dto.NewErrorResponse("internal server error", fiber.StatusInternalServerError).Send(ctx)
	}
	return ctx.JSON(schedules)
}

// @Summary get schedules by group ID
// @Description get schedules by group ID
// @Tags schedules
// @Produce json
// @Param groupId path  int    true  "Group ID"
// @Param date query string false "Specific date (yyyy-mm-dd)"
// @Param week query string false "Week of schedules" Enums(previous,current,next)
// @Param weekday query string false "Weekday of schedules" Enums(Sunday,Monday,Tuesday,Wednesday,Thursday,Friday,Saturday)
// @Param day query string false "Relative day" Enums(today,tomorrow)
// @Param title query string false "like title of lessons"
// @Param teacher query string false "like teacher of lessons"
// @Param cabinet query string false "like cabinet of lessons"
// @Success 200 {array}  dto.ScheduleResponse
// @Failure 400 {object} dto.ErrorResponse
// @Failure 404 {object} dto.ErrorResponse
// @Failure 500 {object} dto.ErrorResponse
// @Router /groups/{groupId}/schedules [get]
func (h ScheduleHandler) GetSchedulesByGroupID(ctx fiber.Ctx) error {
	filter, err := h.getFilter(ctx)
	if err != nil {
		return dto.NewErrorResponse(err.Error(), fiber.StatusBadRequest).Send(ctx)
	}

	id := fiber.Params[uint](ctx, "groupId")
	if id == 0 {
		return dto.NewErrorResponse("invalid groupId", fiber.StatusBadRequest).Send(ctx)
	}

	schedules, err := h.scheduleService.GetSchedulesByGroupID(ctx, id, filter)
	if errors.Is(err, domain.ErrNotFound) {
		return dto.NewErrorResponse("group not found", fiber.StatusNotFound).Send(ctx)
	}
	if err != nil {
		h.logger.WithError(err).Error("failed to get schedules")
		return dto.NewErrorResponse("internal server error", fiber.StatusInternalServerError).Send(ctx)
	}
	return ctx.JSON(schedules)
}

func (h ScheduleHandler) getFilter(ctx fiber.Ctx) (filters.ScheduleFilter, error) {
	date := ctx.Query("date")
	week := ctx.Query("week")
	weekday := ctx.Query("weekday")
	day := ctx.Query("day")

	title := ctx.Query("title")
	teacher := ctx.Query("teacher")
	cabinet := ctx.Query("cabinet")

	return filters.NewScheduleFilter(date, week, weekday, day, title, teacher, cabinet)
}
